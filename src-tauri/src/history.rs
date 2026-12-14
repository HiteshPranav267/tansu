//! Version history of the vault, kept in an ordinary git repository in the
//! vault folder. It is off until the user turns it on, uses the installed
//! `git`, and never talks to a remote.
//!
//! Every command names `--git-dir` itself, so a repository that happens to
//! *contain* the vault is never found and never touched.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use serde::Serialize;

use crate::engines::process::{run_capture, run_split};
use crate::error::{AppError, AppResult};
use crate::locking;

/// One git command at a time: two would fight over the index file.
static BUSY: Mutex<()> = Mutex::new(());

const LIMIT: Duration = Duration::from_secs(120);

/// Never part of the history: temp files, and outputs (a run makes them again).
const EXCLUDE: &str = "\
# Written by Tansu
.*.tmp-*
.rename-*
**/*.tansu/outputs/
Thumbs.db
.DS_Store
/.tansu/locked/
/.tansu/lock-work/
/.tansu/sync/
/.tansu/trash/
";

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryInfo {
    /// git's version line, or `None` when it isn't installed.
    pub git: Option<String>,
    /// Tansu commits to this vault's repository.
    pub on: bool,
    /// The vault already has a repository that Tansu didn't turn on.
    pub existing: bool,
    /// When the newest commit was made (ISO 8601).
    pub last: Option<String>,
    pub commits: u64,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Version {
    pub id: String,
    pub at: String,
    pub message: String,
    /// The file's path at that time (it may have been renamed since).
    pub path: String,
    pub added: u32,
    pub removed: u32,
}

fn repo(root: &Path) -> PathBuf {
    root.join(".git")
}

fn run(root: &Path, args: &[&str]) -> Result<(bool, String), String> {
    let mut all: Vec<String> = vec![
        "git".into(),
        "-C".into(),
        root.display().to_string(),
        format!("--git-dir={}", repo(root).display()),
        format!("--work-tree={}", root.display()),
        "--literal-pathspecs".into(),
    ];
    for setting in [
        "core.quotepath=false",
        "core.autocrlf=false", // store exactly what is on disk
        "core.safecrlf=false",
        "core.longpaths=true",
        "core.hooksPath=/dev/null",
        "core.fsmonitor=false",
        "commit.gpgsign=false",
        "advice.addEmbeddedRepo=false",
        "gc.autoDetach=false",
        "user.name=Tansu",
        "user.email=tansu@localhost",
    ] {
        all.push("-c".into());
        all.push(setting.into());
    }
    all.extend(args.iter().map(|a| a.to_string()));
    // Warnings must not end up inside a file we read back.
    run_split(&all, LIMIT).map(|(ok, out, err)| (ok, if ok { out } else { out + &err }))
}

fn git(root: &Path, args: &[&str]) -> AppResult<String> {
    match run(root, args) {
        Ok((true, out)) => Ok(out),
        Ok((false, out)) => Err(AppError::Other(format!("git: {}", out.trim()))),
        Err(_) => Err(AppError::Other(
            "git not found. Install it from git-scm.com to keep a version history".into(),
        )),
    }
}

pub fn is_on(root: &Path) -> bool {
    repo(root).is_dir()
        && matches!(run(root, &["config", "--get", "tansu.history"]), Ok((true, v)) if v.trim() == "true")
}

pub fn info(root: &Path) -> HistoryInfo {
    let git_version = run_capture(&["git".into(), "--version".into()], Duration::from_secs(10))
        .ok()
        .filter(|(ok, _)| *ok)
        .map(|(_, v)| v.trim().to_string());
    let on = git_version.is_some() && is_on(root);
    let line = |args: &[&str]| match run(root, args) {
        Ok((true, v)) if on => Some(v.trim().to_string()).filter(|v| !v.is_empty()),
        _ => None,
    };
    HistoryInfo {
        on,
        existing: !on && repo(root).exists(),
        last: line(&["log", "-1", "--format=%aI"]),
        commits: line(&["rev-list", "--count", "HEAD"])
            .and_then(|n| n.parse().ok())
            .unwrap_or(0),
        git: git_version,
    }
}

/// Turn history on. An existing repository is used as it is.
pub fn enable(root: &Path) -> AppResult<()> {
    if repo(root).is_file() {
        return Err(AppError::Other(
            "this vault is a git worktree or submodule; keep its history with git itself".into(),
        ));
    }
    if !repo(root).is_dir() {
        git(root, &["init", "--quiet"])?;
    }
    git(root, &["config", "tansu.history", "true"])?;
    commit(root).map(|_| ())
}

/// Stop committing. The repository and everything in it stays.
pub fn disable(root: &Path) -> AppResult<()> {
    git(root, &["config", "tansu.history", "false"]).map(|_| ())
}

/// Keep encrypted workspaces out: their plain text must not end up in git.
fn write_exclude(root: &Path) -> AppResult<Vec<String>> {
    let private = locking::protected(root);
    let file = repo(root).join("info").join("exclude");
    let old = fs::read_to_string(&file).unwrap_or_default();
    // Keep whatever the user wrote above our own block.
    let own = old.split("# Written by Tansu").next().unwrap_or_default();
    let mut text = format!("{own}{EXCLUDE}");
    for ws in &private {
        // A workspace name is literal here, so escape what git would expand.
        let name: String = ws
            .chars()
            .flat_map(|c| ['\\', c].into_iter().skip(!"\\*?[ !#".contains(c) as usize))
            .collect();
        text.push_str(&format!("/{name}/\n"));
    }
    if text != old {
        crate::fsutil::write_atomic(&file, text.as_bytes())?;
    }
    Ok(private)
}

/// Commit everything that changed. `false` when there was nothing to keep.
pub fn commit(root: &Path) -> AppResult<bool> {
    let _one = BUSY.lock().unwrap_or_else(|e| e.into_inner());
    let private = write_exclude(root)?;
    git(root, &["add", "--all", "--", "."])?;
    for ws in &private {
        git(
            root,
            &[
                "rm",
                "-r",
                "--cached",
                "--quiet",
                "--ignore-unmatch",
                "--",
                ws,
            ],
        )?;
    }
    let changed = git(
        root,
        &["diff", "--cached", "--name-only", "-z", "--no-renames"],
    )
    .or_else(|_| git(root, &["ls-files", "-z"]))?;
    let files: Vec<&str> = changed.split('\0').filter(|f| !f.is_empty()).collect();
    if files.is_empty() {
        return Ok(false);
    }
    git(root, &["commit", "--quiet", "-m", &message(&files)])?;
    Ok(true)
}

/// "Lecture 05, RC Filter and 3 more", from the changed files.
fn message(files: &[&str]) -> String {
    let mut names: Vec<String> = Vec::new();
    for f in files {
        let name = match f.split('/').find(|p| p.ends_with(".tansu") && p.len() > 6) {
            Some(bundle) => bundle.trim_end_matches(".tansu").to_string(),
            None if f.starts_with(".tansu/") => "Vault settings".into(),
            None => f.rsplit('/').next().unwrap_or(f).to_string(),
        };
        if !names.contains(&name) {
            names.push(name);
        }
    }
    let rest = names.len().saturating_sub(3);
    names.truncate(3);
    match rest {
        0 => names.join(", "),
        n => format!("{} and {n} more", names.join(", ")),
    }
}

/// Every commit that changed `rel` (a file), newest first, through renames.
pub fn versions(root: &Path, rel: &str) -> AppResult<Vec<Version>> {
    if !is_on(root) || !matches!(run(root, &["rev-parse", "HEAD"]), Ok((true, _))) {
        return Ok(Vec::new());
    }
    let out = git(
        root,
        &[
            "log",
            "--follow",
            "-n300",
            "--numstat",
            "-z",
            "--format=%x1e%H%x1f%aI%x1f%s",
            "--",
            rel,
        ],
    )?;
    Ok(out.split('\u{1e}').filter_map(parse_version).collect())
}

/// `<hash>␟<date>␟<subject>␀⏎<added>⇥<removed>⇥<path>␀`, where a rename has
/// an empty path followed by the old and the new one.
fn parse_version(record: &str) -> Option<Version> {
    let mut head = record.splitn(3, '\u{1f}');
    let (id, at, rest) = (head.next()?, head.next()?, head.next()?);
    let (subject, stat) = rest.split_once('\0')?;
    let stat = stat.trim_start_matches(['\n', '\0']);
    let mut cols = stat.splitn(3, '\t');
    let added = cols.next()?.parse().unwrap_or(0);
    let removed = cols.next()?.parse().unwrap_or(0);
    let names = cols.next()?;
    let path = match names.strip_prefix('\0') {
        Some(renamed) => renamed.split('\0').nth(1)?,
        None => names.split('\0').next()?,
    };
    Some(Version {
        id: id.into(),
        at: at.into(),
        message: subject.into(),
        path: path.into(),
        added,
        removed,
    })
}

/// A file as it was in commit `id`.
pub fn read(root: &Path, id: &str, rel: &str) -> AppResult<String> {
    if id.len() < 7 || !id.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(AppError::Other(format!("bad version: {id}")));
    }
    git(root, &["cat-file", "blob", &format!("{id}:{rel}")])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fsutil::{test_support::scratch_dir, write_atomic};

    fn has_git() -> bool {
        run_capture(&["git".into(), "--version".into()], LIMIT).is_ok()
    }

    #[test]
    fn messages_name_the_notebooks() {
        assert_eq!(
            message(&["MSc/A.tansu/notebook.md", "MSc/A.tansu/meta.json"]),
            "A"
        );
        assert_eq!(
            message(&["a.md", "b.md", "c.md", "d.md", ".tansu/x"]),
            "a.md, b.md, c.md and 2 more"
        );
    }

    #[test]
    fn keeps_versions_through_renames_and_reads_them_back() {
        if !has_git() {
            return;
        }
        let v = scratch_dir("history");
        let w = |p: &str, t: &str| write_atomic(&v.join(p), t.as_bytes()).unwrap();
        w("MSc/A [1].tansu/notebook.md", "one\ntwo\nthree\nfour\r\n");
        w("MSc/A [1].tansu/outputs/c-1.json", "{}");
        assert!(!info(&v).on);
        enable(&v).unwrap();
        assert!(!commit(&v).unwrap(), "nothing new to keep");

        w(
            "MSc/A [1].tansu/notebook.md",
            "one\n2 \u{3a9}\nthree\nfour\r\n",
        );
        assert!(commit(&v).unwrap());
        fs::rename(v.join("MSc/A [1].tansu"), v.join("MSc/B.tansu")).unwrap();
        assert!(commit(&v).unwrap());

        let list = versions(&v, "MSc/B.tansu/notebook.md").unwrap();
        let paths: Vec<_> = list.iter().map(|x| x.path.as_str()).collect();
        assert_eq!(
            paths,
            [
                "MSc/B.tansu/notebook.md",
                "MSc/A [1].tansu/notebook.md",
                "MSc/A [1].tansu/notebook.md"
            ]
        );
        assert_eq!((list[1].added, list[1].removed), (1, 1));
        assert_eq!(
            read(&v, &list[2].id, &list[2].path).unwrap(),
            "one\ntwo\nthree\nfour\r\n"
        );
        assert!(read(&v, "--help!", "x").is_err());

        let i = info(&v);
        assert!(i.on && i.commits == 3 && i.last.is_some());
        // Outputs are not kept.
        assert!(!git(&v, &["ls-files"]).unwrap().contains("outputs"));
        disable(&v).unwrap();
        assert!(info(&v).existing);
        let _ = fs::remove_dir_all(&v);
    }

    #[test]
    fn locked_workspaces_stay_out() {
        if !has_git() {
            return;
        }
        let v = scratch_dir("history-lock");
        let w = |p: &str, t: &str| write_atomic(&v.join(p), t.as_bytes()).unwrap();
        w("MSc/a.md", "a");
        w("My [x] notes/b.md", "b");
        enable(&v).unwrap();
        let listed = || git(&v, &["ls-files", "-z"]).unwrap();
        assert!(listed().contains("b.md"));
        // Protecting it later takes it out of every commit from then on.
        w(".tansu/locked/My [x] notes.tlock", "sealed");
        assert!(commit(&v).unwrap());
        assert_eq!(listed(), "MSc/a.md\0");
        w("My [x] notes/c.md", "c");
        assert!(!commit(&v).unwrap());
        let _ = fs::remove_dir_all(&v);
    }
}
