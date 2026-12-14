use super::*;
use crate::fsutil::{test_support::scratch_dir, write_atomic};

/// Cheap settings, so the tests don't spend their time hashing.
const FAST: Cost = Cost {
    memory: 64,
    passes: 1,
};
const PW: &str = "correct horse";

fn vault() -> (PathBuf, PathBuf) {
    let d = scratch_dir("lock");
    let (v, data) = (d.join("vault"), d.join("data"));
    let w = |p: &str, b: &[u8]| write_atomic(&v.join(p), b).unwrap();
    w("Private/Diary.tansu/notebook.md", b"my secret plan");
    w("Private/Diary.tansu/meta.json", br#"{"id":"nb-1"}"#);
    w("Private/Diary.tansu/assets/big.bin", &vec![5u8; 700_000]);
    w("Private/sub/list.md", "caf\u{e9}".as_bytes());
    fs::create_dir_all(v.join("Private/empty")).unwrap();
    w("MSc/A.tansu/notebook.md", b"public");
    snapshots::Snapshots::new(&data, "nb-1")
        .maybe_take("older secret plan", true)
        .unwrap();
    (v, data)
}

fn files(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut v: Vec<_> = collect(dir, &[])
        .unwrap()
        .into_iter()
        .map(|(k, n, p)| {
            let bytes = if k == Kind::Dir {
                vec![]
            } else {
                fs::read(p).unwrap()
            };
            (n, bytes)
        })
        .collect();
    v.sort();
    v
}

/// Does any file below `dir` contain `text`, in its name or its bytes?
fn contains(dir: &Path, text: &str) -> bool {
    files(dir)
        .iter()
        .any(|(n, b)| n.contains(text) || b.windows(text.len()).any(|w| w == text.as_bytes()))
}

#[test]
fn locks_and_unlocks_without_losing_a_byte() {
    let (v, data) = vault();
    let mut keys = Keys::new();
    let before = files(&v.join("Private"));

    assert!(lock(&v, &data, &mut keys, "Private", Some("short"), FAST).is_err());
    lock(&v, &data, &mut keys, "Private", Some(PW), FAST).unwrap();
    assert!(!v.join("Private").exists());
    assert_eq!(locked(&v), ["Private"]);
    // Nothing readable is left, in the vault or the app data.
    for word in ["secret", "Diary", "caf"] {
        assert!(!contains(&v, word) && !contains(&data, word), "{word}");
    }

    let err = unlock(&v, &data, &mut keys, "Private", "wrong password").unwrap_err();
    assert!(err.to_string().contains("wrong password"), "{err}");
    unlock(&v, &data, &mut keys, "Private", PW).unwrap();
    assert_eq!(files(&v.join("Private")), before);
    assert!(contains(&data, "older secret plan"));
    assert!(locked(&v).is_empty() && protected(&v) == ["Private"]);

    // Changes made while unlocked are locked again, without a password.
    write_atomic(&v.join("Private/new.md"), b"added").unwrap();
    lock(&v, &data, &mut keys, "Private", None, FAST).unwrap();
    assert!(lock(&v, &data, &mut keys, "Private", None, FAST).is_err());
    unlock(&v, &data, &mut keys, "Private", PW).unwrap();
    assert!(v.join("Private/new.md").is_file());

    // After a restart the key is gone: a different password is refused.
    let mut keys = Keys::new();
    assert!(lock(&v, &data, &mut keys, "Private", None, FAST).is_err());
    assert!(lock(&v, &data, &mut keys, "Private", Some("another one"), FAST).is_err());
    assert!(v.join("Private/new.md").is_file());
    assert!(unprotect(&v, &mut keys, "Private", "another one").is_err());
    unprotect(&v, &mut keys, "Private", PW).unwrap();
    assert!(protected(&v).is_empty());
    fs::remove_dir_all(v.parent().unwrap()).unwrap();
}

#[test]
fn a_stranger_folder_never_replaces_locked_notes() {
    let (v, data) = vault();
    let mut keys = Keys::new();
    lock(&v, &data, &mut keys, "Private", Some(PW), FAST).unwrap();
    assert!(check_free(&v, "private/new").is_err() && check_free(&v, "MSc/x").is_ok());
    // Someone makes a folder with that name outside the app.
    write_atomic(&v.join("Private/other.md"), b"x").unwrap();
    assert_eq!(locked(&v), ["Private"]);
    assert!(lock(&v, &data, &mut keys, "Private", Some(PW), FAST).is_err());
    assert!(unlock(&v, &data, &mut keys, "Private", PW).is_err());
    assert!(unprotect(&v, &mut keys, "Private", PW).is_err());
    fs::rename(v.join("Private"), v.join("Other")).unwrap();
    unlock(&v, &data, &mut keys, "Private", PW).unwrap();
    assert!(v.join("Private/Diary.tansu/notebook.md").is_file());
    assert!(check_movable(&v, "Private").is_err() && check_movable(&v, "Other").is_ok());
    fs::remove_dir_all(v.parent().unwrap()).unwrap();
}

#[test]
fn a_damaged_file_never_replaces_anything() {
    let (v, data) = vault();
    let mut keys = Keys::new();
    lock(&v, &data, &mut keys, "Private", Some(PW), FAST).unwrap();
    let a = archive_path(&v, "Private");
    let good = fs::read(&a).unwrap();
    let mut bad = good.clone();
    let n = bad.len();
    bad[n - 3] ^= 1;
    fs::write(&a, &bad).unwrap();
    assert!(unlock(&v, &data, &mut keys, "Private", PW).is_err());
    assert!(!v.join("Private").exists());
    assert!(!work_dir(&v).join("opening/Private").exists());
    fs::write(&a, &good).unwrap();
    unlock(&v, &data, &mut keys, "Private", PW).unwrap();
    fs::remove_dir_all(v.parent().unwrap()).unwrap();
}

#[test]
fn recovers_after_a_crash() {
    let (v, _) = vault();
    let work = work_dir(&v);
    fs::create_dir_all(work.join("closing")).unwrap();
    fs::create_dir_all(work.join("trash/Old-1")).unwrap();
    fs::create_dir_all(work.join("opening/X")).unwrap();
    fs::rename(v.join("Private"), work.join("closing/Private")).unwrap();
    recover(&v);
    assert!(v.join("Private/Diary.tansu/notebook.md").is_file());
    assert!(!work.join("trash").exists() && !work.join("opening").exists());
    assert!(locked(&v).is_empty());
    fs::remove_dir_all(v.parent().unwrap()).unwrap();
}

#[test]
fn only_real_workspaces() {
    for bad in ["", ".tansu", "a/b", "..", "C:"] {
        assert!(check_workspace(bad).is_err(), "{bad}");
    }
}
