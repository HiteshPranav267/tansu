//! Flashcards, the review bench and the mistake log.

use std::collections::{HashMap, HashSet};

use crate::host::State;
use serde::Serialize;

use super::notebook::locate;
use crate::clock::Date;
use crate::error::{AppError, AppResult};
use crate::index::cards::{Card, Trap};
use crate::index::notes::NoteInfo;
use crate::index::VaultIndex;
use crate::notebook::meta;
use crate::review::sm2::{CardState, Grade};
use crate::review::{CardId, CardRow, ReviewStore};
use crate::state::AppState;

/// Notebooks untouched for this long show up on the bench.
const STALE_DAYS: i64 = 14;
/// The heatmap: this week and the 11 before it.
const ACTIVITY_WEEKS: i64 = 12;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CardItem {
    /// Unique across the vault.
    pub id: String,
    pub path: String,
    pub title: String,
    pub workspace: String,
    pub tags: Vec<String>,
    #[serde(flatten)]
    pub card: Card,
    /// `None` until the first review.
    pub due: Option<String>,
    pub is_due: bool,
    pub wrong: u32,
    pub mistake: Option<String>,
    /// Days until the next review for Again, Hard, Good, Easy.
    pub intervals: [i64; 4],
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrapItem {
    pub path: String,
    pub title: String,
    pub workspace: String,
    pub trap: Trap,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StaleNote {
    pub path: String,
    pub title: String,
    pub workspace: String,
    pub days: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DayCount {
    pub day: String,
    pub count: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    pub cards: Vec<CardItem>,
    pub traps: Vec<TrapItem>,
    pub stale: Vec<StaleNote>,
    /// First day of the heatmap (a Monday).
    pub from: String,
    pub activity: Vec<DayCount>,
}

fn date(today: &str) -> AppResult<Date> {
    Date::parse(today).ok_or_else(|| AppError::Other(format!("bad date {today}")))
}

/// What review history is filed under: the notebook's id, which survives
/// renames, or the path for plain `.md` files, which have no id.
pub fn note_key(id: Option<&str>, path: &str) -> String {
    id.map_or_else(|| format!("path:{path}"), str::to_string)
}

fn key_of(n: &NoteInfo) -> String {
    note_key(n.id.as_deref(), &n.path)
}

/// Run `f` with the index and the review history (always locked in this order).
fn with_both<T>(
    state: &AppState,
    f: impl FnOnce(&mut VaultIndex, &mut ReviewStore) -> AppResult<T>,
) -> AppResult<T> {
    let mut index = state.index.lock().unwrap_or_else(|e| e.into_inner());
    let mut reviews = state.reviews.lock().unwrap_or_else(|e| e.into_inner());
    let index = index
        .as_mut()
        .ok_or_else(|| AppError::Other("the index is still being built".into()))?;
    let reviews = reviews
        .as_mut()
        .ok_or_else(|| AppError::Other("the review history could not be opened".into()))?;
    f(index, reviews)
}

fn card_item(n: &NoteInfo, card: &Card, row: Option<&CardRow>, today: Date) -> CardItem {
    let fresh = CardState::new(today);
    let state = row.map_or(&fresh, |r| &r.state);
    CardItem {
        id: format!("{}/{}", key_of(n), card.key),
        path: n.path.clone(),
        title: n.title.clone(),
        workspace: n.workspace.clone(),
        tags: n.tags.iter().map(|t| t.to_lowercase()).collect(),
        card: card.clone(),
        due: row.map(|r| r.state.due.iso()),
        is_due: state.due <= today,
        wrong: row.map_or(0, |r| r.wrong),
        mistake: row.and_then(|r| r.mistake.clone()),
        intervals: state.previews(today),
    }
}

fn overview(index: &VaultIndex, reviews: &ReviewStore, today: Date) -> AppResult<Overview> {
    let rows = reviews.cards()?;
    let opened = reviews.last_opened()?;
    let mut notes: Vec<&NoteInfo> = index.notes.values().collect();
    notes.sort_by(|a, b| a.path.cmp(&b.path));

    let mut cards = Vec::new();
    let mut traps = Vec::new();
    // The same question twice in a notebook (or a notebook copied by hand,
    // id and all) is one card.
    let mut seen: HashSet<CardId> = HashSet::new();
    for n in &notes {
        for c in &n.cards {
            let id = (key_of(n), c.key.clone());
            if seen.insert(id.clone()) {
                cards.push(card_item(n, c, rows.get(&id), today));
            }
        }
        traps.extend(n.traps.iter().map(|t| TrapItem {
            path: n.path.clone(),
            title: n.title.clone(),
            workspace: n.workspace.clone(),
            trap: t.clone(),
        }));
    }
    let from = today.monday().plus(-7 * (ACTIVITY_WEEKS - 1));
    Ok(Overview {
        cards,
        traps,
        stale: stale(&notes, &opened, today),
        from: from.iso(),
        activity: reviews
            .activity(from)?
            .into_iter()
            .map(|(d, count)| DayCount {
                day: d.iso(),
                count,
            })
            .collect(),
    })
}

/// Notebooks neither opened nor edited for two weeks, longest first.
/// Component cards are reference material, so they never count.
fn stale(notes: &[&NoteInfo], opened: &HashMap<String, Date>, today: Date) -> Vec<StaleNote> {
    let mut v: Vec<StaleNote> = notes
        .iter()
        .filter(|n| n.kind.as_deref() != Some("part"))
        .filter_map(|n| {
            let edited = n.modified.as_deref().and_then(Date::parse);
            let last = edited.max(opened.get(&key_of(n)).copied())?;
            let days = today.days - last.days;
            (days >= STALE_DAYS).then(|| StaleNote {
                path: n.path.clone(),
                title: n.title.clone(),
                workspace: n.workspace.clone(),
                days,
            })
        })
        .collect();
    v.sort_by(|a, b| b.days.cmp(&a.days).then(a.path.cmp(&b.path)));
    v
}

/// Everything the review screens show.
#[cfg_attr(feature = "desktop", tauri::command)]
pub fn review_overview(state: State<'_, AppState>, today: String) -> AppResult<Overview> {
    let today = date(&today)?;
    with_both(&state, |index, reviews| {
        reviews.sync()?;
        overview(index, reviews, today)
    })
}

/// Grade a card 1–4 (Again, Hard, Good, Easy). Returns it with its new schedule.
#[cfg_attr(feature = "desktop", tauri::command)]
pub fn grade_card(
    state: State<'_, AppState>,
    path: String,
    key: String,
    grade: u8,
    today: String,
) -> AppResult<CardItem> {
    let today = date(&today)?;
    let grade =
        Grade::from_number(grade).ok_or_else(|| AppError::Other(format!("bad grade {grade}")))?;
    let root = state.vault_root()?;
    with_both(&state, |index, reviews| {
        // A bundle without an id gets one now, so its history survives a rename.
        if index.notes.get(&path).is_some_and(|n| n.id.is_none()) {
            if let Some(bundle) = locate(&root, &path)?.bundle {
                meta::ensure_id(&bundle)?;
                index.refresh(&path)?;
            }
        }
        let (n, card) = find(index, &path, &key)?;
        let id = (key_of(n), key.clone());
        reviews.grade(&id, grade, today)?;
        Ok(card_item(n, card, reviews.cards()?.get(&id), today))
    })
}

/// File a wrong answer under a type in the mistake log.
#[cfg_attr(feature = "desktop", tauri::command)]
pub fn tag_mistake(
    state: State<'_, AppState>,
    path: String,
    key: String,
    kind: String,
    today: String,
) -> AppResult<()> {
    let today = date(&today)?;
    let kind = kind.trim().to_lowercase();
    if kind.is_empty() {
        return Err(AppError::Other("the mistake type is empty".into()));
    }
    with_both(&state, |index, reviews| {
        let (n, _) = find(index, &path, &key)?;
        reviews.mistake(&(key_of(n), key.clone()), &kind, today)
    })
}

fn find<'a>(index: &'a VaultIndex, path: &str, key: &str) -> AppResult<(&'a NoteInfo, &'a Card)> {
    index
        .notes
        .get(path)
        .and_then(|n| n.cards.iter().find(|c| c.key == key).map(|c| (n, c)))
        .ok_or_else(|| AppError::Other("that card is no longer in the notebook".into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fsutil::test_support::scratch_dir;
    use std::fs;

    fn bundle(root: &std::path::Path, rel: &str, meta: &str, text: &str) {
        let dir = root.join(rel);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("meta.json"), meta).unwrap();
        fs::write(dir.join("notebook.md"), text).unwrap();
    }

    #[test]
    fn collects_cards_traps_and_stale_notebooks() {
        let dir = scratch_dir("overview");
        let root = dir.join("vault");
        bundle(
            &root,
            "MSc/A.tansu",
            r#"{"id":"nb-a","modified":"2026-11-01T00:00:00Z"}"#,
            "---\ntags: [VLSI]\n---\nQ: one? :: A: 1\nQ: two? :: A: 2\n\n\
             Q: One? :: A: same card\n\n> [!trap] Sign #signs\n> text\n",
        );
        bundle(
            &root,
            "MSc/B.tansu",
            r#"{"id":"nb-b","modified":"2026-11-01T00:00:00Z"}"#,
            "hello\n",
        );
        bundle(
            &root,
            "MSc/Part.tansu",
            r#"{"id":"nb-p","modified":"2026-01-01T00:00:00Z"}"#,
            "---\ntype: part\n---\n",
        );
        let index = VaultIndex::build(&root, &dir.join("idx")).unwrap();
        let mut reviews =
            ReviewStore::open(ReviewStore::log_path(&root), &dir.join("r.db")).unwrap();
        let today = Date::parse("2026-12-13").unwrap();
        let key = index.notes["MSc/A.tansu"].cards[0].key.clone();
        reviews
            .grade(&("nb-a".into(), key), Grade::Good, today)
            .unwrap();
        reviews.opened("nb-b", today).unwrap();

        let o = overview(&index, &reviews, today).unwrap();
        assert_eq!(o.cards.len(), 2);
        assert_eq!(o.cards[0].due.as_deref(), Some("2026-12-14"));
        assert!(!o.cards[0].is_due);
        assert!(o.cards[1].is_due && o.cards[1].due.is_none());
        assert_eq!(o.cards[0].tags, ["vlsi"]);
        assert_eq!(o.cards[1].intervals, [0, 1, 1, 4]);
        assert_eq!(o.traps[0].trap.tags, ["signs"]);
        let stale: Vec<_> = o.stale.iter().map(|s| (s.path.as_str(), s.days)).collect();
        assert_eq!(stale, [("MSc/A.tansu", 42)]);
        assert_eq!(o.from, "2026-09-21");
        assert_eq!(o.activity.len(), 1);
        drop((index, reviews));
        let _ = fs::remove_dir_all(&dir);
    }
}
