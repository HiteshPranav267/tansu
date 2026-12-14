//! Phone and computer against each other, over a real connection on this
//! machine, with both vaults in temporary folders.

use std::fs;
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};

use super::client::{self, Report};
use super::server::{devices, forget, Server};
use crate::crypto::Cost;
use crate::fsutil::test_support::scratch_dir;
use crate::locking;

const FAST: Cost = Cost {
    memory: 64,
    passes: 1,
};

struct Pair {
    dir: PathBuf,
    server: Server,
}

impl Pair {
    /// `files` are on the computer; the phone starts empty.
    fn new(label: &str, files: &[(&str, &str)]) -> Self {
        let dir = scratch_dir(label);
        for d in ["computer", "phone", "computer-data", "phone-data"] {
            fs::create_dir_all(dir.join(d)).unwrap();
        }
        let vault = dir.join("computer");
        let server = Server::start(
            (Ipv4Addr::LOCALHOST, 0),
            dir.join("computer-data"),
            FAST,
            move || Some(vault.clone()),
            || {},
        )
        .unwrap();
        let p = Self { dir, server };
        for (f, text) in files {
            p.write("computer", f, text);
        }
        let code = p.server.new_code().unwrap();
        client::pair(&p.dir.join("phone-data"), &p.address(), &code, "P", FAST).unwrap();
        p
    }
    fn address(&self) -> String {
        format!("127.0.0.1:{}", self.server.port)
    }
    fn root(&self, side: &str) -> PathBuf {
        self.dir.join(side)
    }
    fn write(&self, side: &str, rel: &str, text: &str) {
        let p = self.root(side).join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, text).unwrap();
    }
    fn read(&self, side: &str, rel: &str) -> Option<String> {
        fs::read_to_string(self.root(side).join(rel)).ok()
    }
    fn remove(&self, side: &str, rel: &str) {
        let p = self.root(side).join(rel);
        if p.is_dir() {
            fs::remove_dir_all(p).unwrap();
        } else {
            fs::remove_file(p).unwrap();
        }
    }
    fn try_sync(&self, sure: bool) -> crate::error::AppResult<Report> {
        client::sync(
            &self.root("phone"),
            &self.dir.join("phone-data"),
            sure,
            &mut Vec::new(),
            &|_, _| {},
        )
    }
    fn sync(&self) -> Report {
        let r = self.try_sync(false).unwrap();
        assert_eq!(r.would_delete, None);
        assert!(r.problems.is_empty(), "{:?}", r.problems);
        r
    }
    /// Both sides have the same files, and a second sync has nothing to do.
    fn assert_settled(&self) {
        let r = self.sync();
        assert_eq!((r.pulled, r.pushed, r.deleted), (0, 0, 0));
        let list = |s: &str| {
            let data = self.dir.join(format!("{s}-data"));
            super::files::list(&self.root(s), &data).unwrap().files
        };
        assert_eq!(list("phone"), list("computer"));
    }
    fn trash(&self, side: &str) -> Vec<String> {
        fn walk(d: &Path, out: &mut Vec<String>) {
            for e in fs::read_dir(d).into_iter().flatten().flatten() {
                if e.path().is_dir() {
                    walk(&e.path(), out);
                } else {
                    out.push(e.file_name().to_string_lossy().into_owned());
                }
            }
        }
        let mut v = Vec::new();
        walk(&self.root(side).join(".tansu/trash"), &mut v);
        v
    }
}

impl Drop for Pair {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

const NOTE: &str = "MSc/A.tansu/notebook.md";
const META: &str = "MSc/A.tansu/meta.json";

#[test]
fn files_travel_both_ways() {
    let big = "x".repeat(2 * super::server::CHUNK + 17);
    let p = Pair::new(
        "sync-both",
        &[
            (NOTE, "one"),
            (META, "{\"id\":\"nb-1\"}"),
            ("MSc/A.tansu/assets/big é.txt", &big),
            ("MSc/empty.md", ""),
            (".tansu/library.toml", "lib"),
            (".git/config", "private"),
        ],
    );
    let r = p.sync();
    assert_eq!((r.pulled, r.pushed), (5, 0));
    assert_eq!(p.read("phone", NOTE).unwrap(), "one");
    assert!(p.read("phone", "MSc/A.tansu/assets/big é.txt") == Some(big.clone()));
    assert_eq!(p.read("phone", "MSc/empty.md").unwrap(), "");
    assert_eq!(p.read("phone", ".git/config"), None);
    p.assert_settled();

    p.write("phone", NOTE, "two");
    p.write("phone", "Personal/new.md", &big);
    p.write("computer", "MSc/empty.md", "not any more");
    let r = p.sync();
    assert_eq!((r.pulled, r.pushed), (1, 2));
    assert_eq!(p.read("computer", NOTE).unwrap(), "two");
    assert!(p.read("computer", "Personal/new.md") == Some(big));
    assert_eq!(p.read("phone", "MSc/empty.md").unwrap(), "not any more");
    p.assert_settled();
}

#[test]
fn deleted_files_go_to_the_trash() {
    let p = Pair::new(
        "sync-delete",
        &[(NOTE, "one"), ("a.md", "a"), ("b.md", "b")],
    );
    p.sync();
    p.remove("phone", "a.md");
    p.remove("computer", "MSc/A.tansu");
    let r = p.sync();
    assert_eq!(r.deleted, 2);
    assert_eq!(p.read("computer", "a.md"), None);
    assert!(!p.root("phone").join("MSc/A.tansu").exists());
    assert_eq!(p.trash("computer"), ["a.md"]);
    assert_eq!(p.trash("phone"), ["notebook.md"]);
    p.assert_settled();
}

#[test]
fn a_notebook_changed_on_both_sides_is_kept_twice() {
    let p = Pair::new("sync-clash", &[(NOTE, "one"), (META, "{\"id\":\"nb-1\"}")]);
    p.sync();
    p.write("phone", NOTE, "phone");
    p.write("computer", NOTE, "computer");
    let r = p.sync();
    let [kept] = r.kept.as_slice() else {
        panic!("{:?}", r.kept)
    };
    assert!(kept.starts_with("MSc/A (phone 20") && kept.ends_with(").tansu"));
    for side in ["phone", "computer"] {
        assert_eq!(p.read(side, NOTE).unwrap(), "computer");
        let copy = format!("{kept}/notebook.md");
        assert_eq!(p.read(side, &copy).unwrap(), "phone");
        let meta = p.read(side, &format!("{kept}/meta.json")).unwrap();
        assert!(meta.contains("nb-") && !meta.contains("nb-1\""), "{meta}");
    }
    p.assert_settled();
}

#[test]
fn review_logs_and_details_are_joined() {
    let log = ".tansu/reviews.jsonl";
    let p = Pair::new(
        "sync-join",
        &[(log, "1\n"), (META, "{\"id\":\"n\"}"), (NOTE, "t")],
    );
    p.sync();
    p.write("phone", log, "1\n2\n");
    p.write("computer", log, "1\n3\n");
    p.write(
        "phone",
        META,
        r#"{"id":"n","modified":"2026-02-01","tags":["p"]}"#,
    );
    p.write(
        "computer",
        META,
        r#"{"id":"n","modified":"2026-01-01","params":{}}"#,
    );
    let r = p.sync();
    assert!(r.kept.is_empty());
    for side in ["phone", "computer"] {
        assert_eq!(p.read(side, log).unwrap(), "1\n3\n2\n");
        let m: serde_json::Value = serde_json::from_str(&p.read(side, META).unwrap()).unwrap();
        assert_eq!(m["modified"], "2026-02-01");
        assert_eq!(m["tags"][0], "p");
        assert!(m["params"].is_object());
    }
    p.assert_settled();
}

#[test]
fn asks_before_a_large_deletion() {
    let names: Vec<String> = (0..20).map(|i| format!("n{i}.md")).collect();
    let files: Vec<(&str, &str)> = names.iter().map(|n| (n.as_str(), "x")).collect();
    let p = Pair::new("sync-wipe", &files);
    p.sync();
    for n in &names {
        p.remove("phone", n);
    }
    let r = p.try_sync(false).unwrap();
    assert_eq!((r.would_delete, r.deleted), (Some(20), 0));
    assert!(p.read("computer", "n0.md").is_some());
    let r = p.try_sync(true).unwrap();
    assert_eq!(r.deleted, 20);
    assert_eq!(p.trash("computer").len(), 20);
}

#[test]
fn workspaces_with_a_password_travel_locked() {
    let p = Pair::new("sync-lock", &[("Diary/a.md", "secret"), ("b.md", "b")]);
    p.sync();
    assert_eq!(p.read("phone", "Diary/a.md").unwrap(), "secret");

    let (root, data) = (p.root("computer"), p.dir.join("computer-data"));
    let mut keys = locking::Keys::new();
    let pass = Some("long password");
    locking::lock(&root, &data, &mut keys, "Diary", pass, FAST).unwrap();
    p.sync();
    // The plain copy is gone from the phone, without leaving one in the trash.
    assert!(!p.root("phone").join("Diary").exists());
    assert!(p.trash("phone").is_empty());
    p.assert_settled();

    // Opened and changed on the phone: nothing leaves it until it is locked.
    let (proot, pdata) = (p.root("phone"), p.dir.join("phone-data"));
    let mut pkeys = locking::Keys::new();
    locking::unlock(&proot, &pdata, &mut pkeys, "Diary", "long password").unwrap();
    p.write("phone", "Diary/a.md", "changed");
    let r = p.sync();
    assert_eq!((r.pushed, r.pulled, r.deleted), (0, 0, 0));
    assert!(!root.join("Diary").exists());
    locking::lock(&proot, &pdata, &mut pkeys, "Diary", None, FAST).unwrap();
    assert_eq!(p.sync().pushed, 1);
    locking::unlock(&root, &data, &mut keys, "Diary", "long password").unwrap();
    assert_eq!(p.read("computer", "Diary/a.md").unwrap(), "changed");

    // Unlocked on the computer: the phone still can't see the plain notes.
    p.sync();
    assert!(!proot.join("Diary").exists());

    // Password removed: they are ordinary notes again, in one sync.
    locking::unprotect(&root, &mut keys, "Diary", "long password").unwrap();
    p.sync();
    assert_eq!(p.read("phone", "Diary/a.md").unwrap(), "changed");
    p.assert_settled();
}

#[test]
fn edits_survive_a_password_set_meanwhile() {
    let p = Pair::new("sync-lock-edit", &[("Diary/a.md", "one")]);
    p.sync();
    p.write("phone", "Diary/a.md", "phone");
    let (root, data) = (p.root("computer"), p.dir.join("computer-data"));
    let mut keys = locking::Keys::new();
    let pass = Some("long password");
    locking::lock(&root, &data, &mut keys, "Diary", pass, FAST).unwrap();
    for _ in 0..2 {
        let r = p.try_sync(false).unwrap();
        assert!(!r.problems.is_empty());
        assert_eq!(p.read("phone", "Diary/a.md").unwrap(), "phone");
        assert!(!root.join("Diary").exists());
    }
    locking::unlock(&root, &data, &mut keys, "Diary", "long password").unwrap();
    locking::unprotect(&root, &mut keys, "Diary", "long password").unwrap();
    p.sync();
    assert_eq!(p.read("computer", "Diary/a.md").unwrap(), "phone");
}

#[test]
fn strangers_and_wrong_codes_are_turned_away() {
    let p = Pair::new("sync-auth", &[("a.md", "a")]);
    let other = p.dir.join("other-data");
    let try_code = |code: &str| client::pair(&other, &p.address(), code, "Q", FAST);

    // No code on the screen: the first one was used up by the pairing.
    assert!(try_code("00000-00000").is_err());
    let code = p.server.new_code().unwrap();
    for _ in 0..5 {
        assert!(try_code("00000-00000").is_err());
    }
    // Too many tries: now even the right one is refused.
    assert!(try_code(&code).is_err());
    assert!(client::computer(&other).is_none());
    let code = p.server.new_code().unwrap();
    try_code(&code.to_lowercase()).unwrap();

    // A phone that was forgotten can't come back.
    let data = p.dir.join("computer-data");
    p.sync();
    let all = devices(&data);
    assert_eq!(all.len(), 2);
    assert!(all[0].last_sync.is_some() || all[0].name == "P");
    forget(&data, &all[0].id).unwrap();
    let e = p.try_sync(false).unwrap_err().to_string();
    assert!(e.contains("pair again"), "{e}");
}

#[test]
fn paths_from_the_other_side_stay_in_the_vault() {
    let root = scratch_dir("sync-paths");
    let place = |p: &str| super::files::place(&root, p);
    for bad in [
        "../x.md",
        "/x.md",
        "a/../../x",
        "C:/x",
        "a\\b",
        ".git/hooks/pre-commit",
        ".tansu/sync/x",
        ".tansu/locked/a.open",
        "a/.x.tmp-1",
        "a//b",
        "a/b.",
        "what?.md",
        "",
    ] {
        assert!(place(bad).is_err(), "{bad}");
    }
    for good in [
        "a.md",
        "A b/ü (2).tansu/notebook.md",
        ".tansu/locked/a.tlock",
    ] {
        assert!(place(good).is_ok(), "{good}");
    }
    fs::remove_dir_all(&root).unwrap();
}
