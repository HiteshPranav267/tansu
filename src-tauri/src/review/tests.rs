use super::*;
use crate::fsutil::test_support::scratch_dir;

fn day(s: &str) -> Date {
    Date::parse(s).unwrap()
}

fn id(card: &str) -> CardId {
    ("nb-1".into(), card.into())
}

#[test]
fn history_survives_losing_the_database() {
    let dir = scratch_dir("review");
    let log = ReviewStore::log_path(&dir);
    let db = dir.join("cache/review.db");
    let d1 = day("2026-12-13");

    let mut s = ReviewStore::open(log.clone(), &db).unwrap();
    s.grade(&id("a"), Grade::Good, d1).unwrap();
    s.grade(&id("b"), Grade::Again, d1).unwrap();
    s.mistake(&id("b"), "units", d1).unwrap();
    s.grade(&id("a"), Grade::Good, day("2026-12-14")).unwrap();
    let live = s.cards().unwrap();
    assert_eq!(live[&id("a")].state.due, day("2026-12-20"));
    assert_eq!(live[&id("b")].wrong, 1);
    assert_eq!(live[&id("b")].mistake.as_deref(), Some("units"));
    drop(s);

    // Deleted, then damaged: both times the log gives the same answer back.
    fs::remove_file(&db).unwrap();
    for _ in 0..2 {
        let s = ReviewStore::open(log.clone(), &db).unwrap();
        let again = s.cards().unwrap();
        assert_eq!(again.len(), 2);
        for (k, v) in &live {
            assert_eq!(again[k].state, v.state);
            assert_eq!(again[k].mistake, v.mistake);
        }
        assert_eq!(s.activity(d1).unwrap(), [(d1, 2), (day("2026-12-14"), 1)]);
        drop(s);
        fs::write(&db, b"this is not a database, only some text").unwrap();
    }
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn reads_outside_changes_and_skips_broken_lines() {
    let dir = scratch_dir("review-log");
    let log = ReviewStore::log_path(&dir);
    let t = day("2026-12-13");
    let mut s = ReviewStore::open(log.clone(), &dir.join("r.db")).unwrap();
    s.grade(&id("a"), Grade::Good, t).unwrap();

    // A crash cut the last line short.
    let mut text = fs::read_to_string(&log).unwrap();
    text.push_str("{\"event\":\"review\",\"at\":\"20");
    fs::write(&log, &text).unwrap();
    s.grade(&id("b"), Grade::Easy, t).unwrap();
    assert_eq!(s.cards().unwrap().len(), 2);
    assert_eq!(fs::read_to_string(&log).unwrap().lines().count(), 3);

    // Another computer's reviews arrive.
    let mut text = fs::read_to_string(&log).unwrap();
    text.push_str(
        "{\"event\":\"review\",\"at\":\"2026-12-01T10:00:00Z\",\"day\":\"2026-12-01\",\
         \"note\":\"nb-2\",\"card\":\"c\",\"grade\":4}\n",
    );
    fs::write(&log, &text).unwrap();
    s.sync().unwrap();
    let cards = s.cards().unwrap();
    assert_eq!(cards.len(), 3);
    assert_eq!(
        cards[&("nb-2".to_string(), "c".to_string())].state.due,
        day("2026-12-05")
    );
    drop(s);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn remembers_when_notebooks_were_opened() {
    let dir = scratch_dir("review-open");
    let s = ReviewStore::open(dir.join("log"), &dir.join("r.db")).unwrap();
    s.opened("nb-1", day("2026-12-01")).unwrap();
    s.opened("nb-1", day("2026-12-13")).unwrap();
    assert_eq!(s.last_opened().unwrap()["nb-1"], day("2026-12-13"));
    drop(s);
    fs::remove_dir_all(&dir).unwrap();
}
