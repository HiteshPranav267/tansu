//! Review history.
//!
//! Every grade is one line in `<vault>/.tansu/reviews.jsonl`, which is only
//! ever appended to. That file is the truth: it travels with the vault and can
//! be read without Tansu. The SQLite database in the app-data folder is a cache
//! replayed from it, so deleting the database loses nothing that matters.

pub mod sm2;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::clock::{now_iso, Date};
use crate::error::{AppError, AppResult};
use sm2::{CardState, Grade};

/// One line of the log.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "lowercase")]
pub enum Event {
    /// A card was graded.
    Review {
        at: String,
        /// The local date, as the user saw it.
        day: String,
        note: String,
        card: String,
        grade: u8,
    },
    /// A wrong answer was given a type ("units", "signs") for the mistake log.
    Mistake {
        at: String,
        day: String,
        note: String,
        card: String,
        #[serde(rename = "type")]
        kind: String,
    },
}

impl Event {
    fn at(&self) -> &str {
        match self {
            Event::Review { at, .. } | Event::Mistake { at, .. } => at,
        }
    }
}

/// (notebook id, card key)
pub type CardId = (String, String);

/// A card's schedule plus what the mistake log shows.
#[derive(Debug, Clone)]
pub struct CardRow {
    pub state: CardState,
    /// How often it was answered "Again".
    pub wrong: u32,
    pub mistake: Option<String>,
}

pub struct ReviewStore {
    db: Connection,
    log: PathBuf,
    /// Size of the log when it was last read. A different size means someone
    /// else (git pull, sync) changed it, so it is replayed.
    log_len: u64,
}

fn sql(e: rusqlite::Error) -> AppError {
    AppError::Other(format!("review database: {e}"))
}

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS cards (
    note TEXT NOT NULL, card TEXT NOT NULL,
    ease REAL NOT NULL, interval INTEGER NOT NULL, reps INTEGER NOT NULL,
    lapses INTEGER NOT NULL, due INTEGER NOT NULL,
    wrong INTEGER NOT NULL, mistake TEXT,
    PRIMARY KEY (note, card)
);
CREATE TABLE IF NOT EXISTS activity (day INTEGER PRIMARY KEY, reviews INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS opened (note TEXT PRIMARY KEY, day INTEGER NOT NULL);
";

impl ReviewStore {
    pub fn log_path(root: &Path) -> PathBuf {
        root.join(".tansu").join("reviews.jsonl")
    }

    pub fn open(log: PathBuf, db_path: &Path) -> AppResult<Self> {
        if let Some(dir) = db_path.parent() {
            fs::create_dir_all(dir)?;
        }
        let connect = || -> rusqlite::Result<Connection> {
            let db = Connection::open(db_path)?;
            db.execute_batch(SCHEMA)?;
            Ok(db)
        };
        // A damaged cache is thrown away and made again from the log.
        let db = match connect() {
            Ok(db) => db,
            Err(_) => {
                fs::remove_file(db_path)?;
                connect().map_err(sql)?
            }
        };
        let mut store = Self {
            db,
            log,
            log_len: 0,
        };
        store.replay()?;
        Ok(store)
    }

    fn len_on_disk(&self) -> u64 {
        fs::metadata(&self.log).map(|m| m.len()).unwrap_or(0)
    }

    /// Pick up changes made to the log outside the app.
    pub fn sync(&mut self) -> AppResult<()> {
        if self.len_on_disk() != self.log_len {
            self.replay()?;
        }
        Ok(())
    }

    /// Rebuild the cards and activity tables from the log.
    fn replay(&mut self) -> AppResult<()> {
        let bytes = match fs::read(&self.log) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(e) => return Err(e.into()),
        };
        let text = String::from_utf8_lossy(&bytes);
        // A line that can't be read (cut off by a crash, a merge marker) is skipped.
        let mut events: Vec<Event> = text
            .lines()
            .filter_map(|l| serde_json::from_str(l).ok())
            .collect();
        // Merged logs from two computers can be out of order. The sort is stable.
        events.sort_by(|a, b| a.at().cmp(b.at()));

        // One transaction: all of it or none, and much faster than many small writes.
        let tx = self.db.transaction().map_err(sql)?;
        tx.execute_batch("DELETE FROM cards; DELETE FROM activity;")
            .map_err(sql)?;
        for e in &events {
            apply(&tx, e).map_err(sql)?;
        }
        tx.commit().map_err(sql)?;
        self.log_len = bytes.len() as u64;
        Ok(())
    }

    fn append(&mut self, event: &Event) -> AppResult<()> {
        self.sync()?;
        if let Some(dir) = self.log.parent() {
            fs::create_dir_all(dir)?;
        }
        let mut f = OpenOptions::new()
            .read(true)
            .append(true)
            .create(true)
            .open(&self.log)?;
        let mut line = String::new();
        // If the last write was cut off, don't glue this line onto it.
        if f.metadata()?.len() > 0 {
            let mut last = [0u8];
            f.seek(SeekFrom::End(-1))?;
            f.read_exact(&mut last)?;
            if last != *b"\n" {
                line.push('\n');
            }
        }
        line.push_str(&serde_json::to_string(event)?);
        line.push('\n');
        f.write_all(line.as_bytes())?;
        f.sync_all()?;
        // Only now the cache: if this fails, the next sync replays the log.
        apply(&self.db, event).map_err(sql)?;
        self.log_len = f.metadata()?.len();
        Ok(())
    }

    pub fn grade(&mut self, id: &CardId, grade: Grade, today: Date) -> AppResult<()> {
        self.append(&Event::Review {
            at: now_iso(),
            day: today.iso(),
            note: id.0.clone(),
            card: id.1.clone(),
            grade: grade as u8,
        })
    }

    pub fn mistake(&mut self, id: &CardId, kind: &str, today: Date) -> AppResult<()> {
        self.append(&Event::Mistake {
            at: now_iso(),
            day: today.iso(),
            note: id.0.clone(),
            card: id.1.clone(),
            kind: kind.to_string(),
        })
    }

    /// Remember that a notebook was opened (only in the cache; if it is lost,
    /// the date the notebook was last edited is used instead).
    pub fn opened(&self, note: &str, day: Date) -> AppResult<()> {
        self.db
            .execute(
                "INSERT INTO opened VALUES (?1, ?2) \
                 ON CONFLICT(note) DO UPDATE SET day = excluded.day",
                params![note, day.days],
            )
            .map_err(sql)?;
        Ok(())
    }

    pub fn last_opened(&self) -> AppResult<HashMap<String, Date>> {
        let mut q = self
            .db
            .prepare("SELECT note, day FROM opened")
            .map_err(sql)?;
        let rows = q
            .query_map([], |r| Ok((r.get(0)?, Date { days: r.get(1)? })))
            .map_err(sql)?;
        rows.collect::<rusqlite::Result<_>>().map_err(sql)
    }

    pub fn cards(&self) -> AppResult<HashMap<CardId, CardRow>> {
        let mut q = self.db.prepare("SELECT * FROM cards").map_err(sql)?;
        let rows = q
            .query_map([], |r| Ok(((r.get(0)?, r.get(1)?), card_row(r)?)))
            .map_err(sql)?;
        rows.collect::<rusqlite::Result<_>>().map_err(sql)
    }

    /// Reviews per day since `from`, oldest first. Days without any are left out.
    pub fn activity(&self, from: Date) -> AppResult<Vec<(Date, u32)>> {
        let mut q = self
            .db
            .prepare("SELECT day, reviews FROM activity WHERE day >= ?1 ORDER BY day")
            .map_err(sql)?;
        let rows = q
            .query_map([from.days], |r| Ok((Date { days: r.get(0)? }, r.get(1)?)))
            .map_err(sql)?;
        rows.collect::<rusqlite::Result<_>>().map_err(sql)
    }
}

/// Columns 2–8 of the `cards` table.
fn card_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<CardRow> {
    Ok(CardRow {
        state: CardState {
            ease: r.get(2)?,
            interval: r.get(3)?,
            reps: r.get(4)?,
            lapses: r.get(5)?,
            due: Date { days: r.get(6)? },
        },
        wrong: r.get(7)?,
        mistake: r.get(8)?,
    })
}

/// Fold one event into the tables. Events with a bad date or grade are ignored.
fn apply(db: &Connection, event: &Event) -> rusqlite::Result<()> {
    match event {
        Event::Review {
            day,
            note,
            card,
            grade,
            ..
        } => {
            let (Some(day), Some(grade)) = (Date::parse(day), Grade::from_number(*grade)) else {
                return Ok(());
            };
            let before = db
                .prepare_cached("SELECT * FROM cards WHERE note = ?1 AND card = ?2")?
                .query_row([note, card], card_row)
                .optional()?;
            let (state, wrong, mistake) = match before {
                Some(b) => (b.state, b.wrong, b.mistake),
                None => (CardState::new(day), 0, None),
            };
            let s = state.graded(grade, day);
            db.prepare_cached("INSERT OR REPLACE INTO cards VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)")?
                .execute(params![
                    note,
                    card,
                    s.ease,
                    s.interval,
                    s.reps,
                    s.lapses,
                    s.due.days,
                    wrong + u32::from(grade == Grade::Again),
                    mistake,
                ])?;
            db.prepare_cached(
                "INSERT INTO activity VALUES (?1, 1) \
                 ON CONFLICT(day) DO UPDATE SET reviews = reviews + 1",
            )?
            .execute([day.days])?;
        }
        Event::Mistake {
            note, card, kind, ..
        } => {
            db.prepare_cached("UPDATE cards SET mistake = ?3 WHERE note = ?1 AND card = ?2")?
                .execute([note, card, kind])?;
        }
    }
    Ok(())
}
