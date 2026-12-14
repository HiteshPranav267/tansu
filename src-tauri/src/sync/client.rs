//! The phone's end: pairs once, and syncs when the user presses Sync.

use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::plan::{is_private, plan, Act};
use super::server::CHUNK;
use super::wire::{hello, read_code, End, Link, Mode};
use super::{files, from_hex, Listing, Manifest, Reply, Request, PORT};
use crate::clock::now_iso;
use crate::crypto::Cost;
use crate::error::{AppError, AppResult};
use crate::fsutil::write_atomic;
use crate::host::other;
use crate::locking;

/// The computer this phone is paired with.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Computer {
    pub name: String,
    pub address: String,
    pub last_sync: Option<String>,
    device: String,
    key: String,
}

/// How a sync went.
#[derive(Debug, Default, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub pulled: usize,
    pub pushed: usize,
    pub deleted: usize,
    /// Copies kept because both sides had changed: their new paths.
    pub kept: Vec<String>,
    /// Files that were left for next time, with the reason.
    pub problems: Vec<String>,
    /// Nothing was done, because this many files would be deleted. Ask, then
    /// sync again with `sure`.
    pub would_delete: Option<usize>,
}

fn dir(data: &Path) -> PathBuf {
    data.join("sync")
}

pub fn computer(data: &Path) -> Option<Computer> {
    let b = fs::read(dir(data).join("computer.json")).ok()?;
    serde_json::from_slice(&b).ok()
}

fn save_computer(data: &Path, c: &Computer) -> AppResult<()> {
    let json = serde_json::to_vec_pretty(c)?;
    Ok(write_atomic(&dir(data).join("computer.json"), &json)?)
}

/// The computer got another address on the network.
pub fn set_address(data: &Path, address: &str) -> AppResult<()> {
    let mut c = computer(data).ok_or_else(|| other("pair with a computer first"))?;
    c.address = address.trim().to_string();
    save_computer(data, &c)
}

/// Forget the computer. The notes stay.
pub fn unpair(data: &Path) -> AppResult<()> {
    for f in ["computer.json", "base.json"] {
        match fs::remove_file(dir(data).join(f)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e.into()),
            _ => {}
        }
    }
    Ok(())
}

fn connect(address: &str) -> AppResult<TcpStream> {
    let address = address.trim();
    let full = if address.contains(':') {
        address.to_string()
    } else {
        format!("{address}:{PORT}")
    };
    let no = |why: &str| other(format!("can't reach the computer at {address}: {why}"));
    let to = full
        .to_socket_addrs()
        .map_err(|_| no("that isn't an address"))?
        .next()
        .ok_or_else(|| no("no such address"))?;
    let s = TcpStream::connect_timeout(&to, Duration::from_secs(5))
        .map_err(|_| no("is Tansu open there with phone sync on, and is it on the same Wi-Fi?"))?;
    s.set_nodelay(true)?;
    s.set_read_timeout(Some(Duration::from_secs(60)))?;
    s.set_write_timeout(Some(Duration::from_secs(30)))?;
    Ok(s)
}

/// Type the code from the computer's screen; get a key for this phone.
pub fn pair(data: &Path, address: &str, code: &str, phone: &str, cost: Cost) -> AppResult<()> {
    let mut s = connect(address)?;
    let wrong = |_| other("the code is wrong or has expired; ask the computer for a new one");
    let nonces = hello(&mut s, Mode::Pair).map_err(wrong)?;
    let key = nonces.code_key(&read_code(code), cost)?;
    let mut link = Link::new(s, &key, &nonces, End::Phone);
    let name = phone.to_string();
    link.send(&Request::Pair { name }, &[]).map_err(wrong)?;
    match link.receive::<Reply>().map_err(wrong)?.0 {
        Reply::Paired {
            device,
            key,
            computer,
        } => {
            // What was synced with another computer says nothing about this one.
            unpair(data)?;
            let c = Computer {
                name: computer,
                address: address.trim().to_string(),
                last_sync: None,
                device,
                key,
            };
            save_computer(data, &c)
        }
        Reply::Refused { why } => Err(other(why)),
        _ => Err(other("unexpected answer")),
    }
}

struct Remote {
    link: Link<TcpStream>,
}

impl Remote {
    fn open(c: &Computer) -> AppResult<Self> {
        let bad = || other("the pairing is damaged; pair again");
        let id = from_hex(&c.device).ok_or_else(bad)?;
        let key = from_hex(&c.key).ok_or_else(bad)?;
        let mut s = connect(&c.address)?;
        let nonces = hello(&mut s, Mode::Device(id))?;
        Ok(Self {
            link: Link::new(s, &key, &nonces, End::Phone),
        })
    }

    fn ask(&mut self, r: &Request, bytes: &[u8]) -> AppResult<(Reply, Vec<u8>)> {
        self.link.send(r, bytes)?;
        match self.link.receive::<Reply>()? {
            (Reply::Refused { why }, _) => Err(other(why)),
            ok => Ok(ok),
        }
    }

    fn list(&mut self) -> AppResult<Listing> {
        match self.ask(&Request::List, &[]) {
            Ok((Reply::Files(l), _)) => Ok(l),
            // It hangs up on phones it doesn't know.
            Err(AppError::Io(_)) | Ok(_) => {
                Err(other("the computer doesn't know this phone; pair again"))
            }
            Err(e) => Err(e),
        }
    }

    fn get(&mut self, path: &str, to: &Path) -> AppResult<()> {
        let mut f = File::create(to)?;
        let mut offset = 0;
        loop {
            let path = path.to_string();
            let (reply, body) = self.ask(&Request::Get { path, offset }, &[])?;
            let Reply::Chunk { size } = reply else {
                return Err(other("unexpected answer"));
            };
            f.write_all(&body)?;
            offset += body.len() as u64;
            if offset >= size || body.is_empty() {
                return Ok(());
            }
        }
    }

    fn put(
        &mut self,
        from: &Path,
        path: &str,
        hash: &str,
        expected: Option<&str>,
    ) -> AppResult<()> {
        let mut f = File::open(from)?;
        let size = f.metadata()?.len();
        let mut offset = 0;
        loop {
            let mut body = Vec::new();
            (&mut f).take(CHUNK as u64).read_to_end(&mut body)?;
            let last = offset + body.len() as u64 >= size || body.is_empty();
            let request = Request::Put {
                path: path.to_string(),
                offset,
                last,
                hash: hash.to_string(),
                expected: expected.map(str::to_string),
            };
            self.ask(&request, &body)?;
            if last {
                return Ok(());
            }
            offset += body.len() as u64;
        }
    }
}

/// Files as they were, on both sides, after the last sync.
struct Base {
    file: PathBuf,
    files: Manifest,
    unsaved: usize,
}

impl Base {
    fn load(data: &Path) -> Self {
        let file = dir(data).join("base.json");
        let files = fs::read(&file)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        Self {
            file,
            files,
            unsaved: 0,
        }
    }

    fn set(&mut self, path: &str, hash: Option<&str>) -> AppResult<()> {
        match hash {
            Some(h) => self.files.insert(path.into(), h.into()),
            None => self.files.remove(path),
        };
        self.unsaved += 1;
        // If the app is stopped half way, only a few files are compared again.
        if self.unsaved >= 50 {
            self.save()?;
        }
        Ok(())
    }

    fn save(&mut self) -> AppResult<()> {
        self.unsaved = 0;
        Ok(write_atomic(&self.file, &serde_json::to_vec(&self.files)?)?)
    }
}

/// Bring both sides together. `progress(done, all)` is called along the way,
/// and `touched` collects the files that changed here, even if it fails.
pub fn sync(
    root: &Path,
    data: &Path,
    sure: bool,
    touched: &mut Vec<String>,
    progress: &dyn Fn(usize, usize),
) -> AppResult<Report> {
    let mut c = computer(data).ok_or_else(|| other("pair with a computer first"))?;
    let mut s = Sync {
        root,
        data,
        remote: Remote::open(&c)?,
        base: Base::load(data),
        report: Report::default(),
        touched,
    };
    // A second round picks up what the first made possible, such as the notes
    // of a workspace whose password was removed on the computer.
    for _ in 0..2 {
        let before = locking::protected(root);
        s.round(sure, progress)?;
        if s.report.would_delete.is_some() || before == locking::protected(root) {
            break;
        }
    }
    if s.report.would_delete.is_none() {
        c.last_sync = Some(now_iso());
        save_computer(data, &c)?;
    }
    Ok(s.report)
}

struct Sync<'a> {
    root: &'a Path,
    data: &'a Path,
    remote: Remote,
    base: Base,
    report: Report,
    /// Files that were written or removed in this vault.
    touched: &'a mut Vec<String>,
}

fn is_deletion(act: Act) -> bool {
    matches!(act, Act::DeleteHere | Act::DeleteThere)
}

impl Sync<'_> {
    fn round(&mut self, sure: bool, progress: &dyn Fn(usize, usize)) -> AppResult<()> {
        let there = self.remote.list()?;
        self.drop_newly_locked(&there)?;
        let mut here = files::list(self.root, self.data)?;
        let mut plan = plan(&self.base.files, &here, &there);
        if !sure && plan.wipes_out(here.files.len(), there.files.len()) {
            let n = plan.steps.iter().filter(|(_, a)| is_deletion(*a)).count();
            self.report.would_delete = Some(n);
            return Ok(());
        }
        if !plan.conflicts.is_empty() {
            let mut copies = Vec::new();
            for unit in &plan.conflicts {
                let copy = files::keep_both(self.root, unit)?;
                self.touched.push(copy.clone());
                copies.push(copy);
            }
            // The copies are new files here, to be sent like any other.
            here = files::list(self.root, self.data)?;
            for p in here.files.keys() {
                if copies.iter().any(|c| files::unit_of(p) == c) {
                    plan.steps.push((p.clone(), Act::Push));
                }
            }
            self.report.kept.extend(copies);
        }
        for p in &plan.same {
            if self.base.files.get(p) != here.files.get(p) {
                self.base.set(p, here.files.get(p).map(String::as_str))?;
            }
        }

        // Deletions last: if the connection breaks, too much is left over
        // rather than too little.
        plan.steps.sort_by_key(|(_, a)| is_deletion(*a));
        let all = plan.steps.len();
        for (i, (path, act)) in plan.steps.iter().enumerate() {
            progress(i, all);
            let h = here.files.get(path).map(String::as_str);
            let t = there.files.get(path).map(String::as_str);
            match self.step(path, *act, h, t) {
                Ok(()) => {}
                Err(AppError::Io(e)) if is_broken(&e) => {
                    self.base.save()?;
                    return Err(other(format!(
                        "the connection was lost after {i} of {all} files; sync again to go on"
                    )));
                }
                Err(e) => self.report.problems.push(e.to_string()),
            }
        }
        progress(all, all);
        self.base.save()
    }

    fn step(&mut self, path: &str, act: Act, h: Option<&str>, t: Option<&str>) -> AppResult<()> {
        match act {
            Act::Pull => {
                let Some(hash) = t else { return Ok(()) };
                // Changed here too, but the computer's wins: keep ours aside.
                let base = self.base.files.get(path).map(String::as_str);
                if h.is_some() && h != base && !path.contains(".tansu/outputs/") {
                    files::copy_to_trash(self.root, path)?;
                }
                self.pull(path, hash, h)?;
                self.touched.push(path.into());
                self.report.pulled += 1;
                self.base.set(path, Some(hash))
            }
            Act::Push => {
                let Some(hash) = h else { return Ok(()) };
                let from = files::place(self.root, path)?;
                self.remote.put(&from, path, hash, t)?;
                self.report.pushed += 1;
                self.base.set(path, Some(hash))
            }
            Act::DeleteHere => {
                if let Some(hash) = h {
                    files::discard(self.root, path, hash)?;
                    self.touched.push(path.into());
                }
                self.report.deleted += 1;
                self.base.set(path, None)
            }
            Act::DeleteThere => {
                if let Some(hash) = t {
                    let request = Request::Delete {
                        path: path.to_string(),
                        expected: hash.to_string(),
                    };
                    self.remote.ask(&request, &[])?;
                }
                self.report.deleted += 1;
                self.base.set(path, None)
            }
            Act::Join | Act::Newest => self.combine(path, act, h, t),
        }
    }

    fn pull(&mut self, path: &str, hash: &str, expected: Option<&str>) -> AppResult<()> {
        let staged = files::staging(self.root)?;
        let result = self
            .remote
            .get(path, &staged)
            .and_then(|()| files::store(self.root, self.data, path, &staged, hash, expected));
        let _ = fs::remove_file(&staged);
        result
    }

    /// Make one file out of both and store it on both sides.
    fn combine(&mut self, path: &str, act: Act, h: Option<&str>, t: Option<&str>) -> AppResult<()> {
        let staged = files::staging(self.root)?;
        let result = self.combine_in(&staged, path, act, h, t);
        let _ = fs::remove_file(&staged);
        result
    }

    fn combine_in(
        &mut self,
        staged: &Path,
        path: &str,
        act: Act,
        h: Option<&str>,
        t: Option<&str>,
    ) -> AppResult<()> {
        self.remote.get(path, staged)?;
        let theirs = fs::read(staged)?;
        let ours = fs::read(files::place(self.root, path)?)?;
        let merged = if act == Act::Join {
            join_lines(&ours, &theirs)
        } else {
            files::copy_to_trash(self.root, path)?;
            newer_meta(&ours, &theirs)
        };
        fs::write(staged, merged)?;
        let hash = files::hash_file(staged)?;
        self.remote.put(staged, path, &hash, t)?;
        files::store(self.root, self.data, path, staged, &hash, h)?;
        self.touched.push(path.into());
        self.report.pulled += 1;
        self.report.pushed += 1;
        self.base.set(path, Some(&hash))
    }

    /// A workspace got a password on the computer: the plain copy here must
    /// go, unless something in it was changed on the phone.
    fn drop_newly_locked(&mut self, there: &Listing) -> AppResult<()> {
        let mine = locking::protected(self.root);
        let new: Vec<&String> = there
            .protected
            .iter()
            .filter(|n| !mine.contains(n) && self.root.join(n).is_dir())
            .collect();
        if new.is_empty() {
            return Ok(());
        }
        let here = files::list(self.root, self.data)?;
        for name in new {
            let prefix = format!("{name}/");
            let edited = here
                .files
                .iter()
                .any(|(p, h)| p.starts_with(&prefix) && self.base.files.get(p) != Some(h));
            if edited {
                self.report.problems.push(format!(
                    "{name} has a password on the computer, but was changed on this phone. \
                     Remove the password there and sync to bring the changes over."
                ));
                continue;
            }
            // Everything in it is on the computer, inside the locked file.
            fs::remove_dir_all(files::place(self.root, name)?)?;
            self.touched.push(name.clone());
            self.base.files.retain(|p, _| !p.starts_with(&prefix));
        }
        self.base.save()
    }
}

fn is_broken(e: &io::Error) -> bool {
    use io::ErrorKind::*;
    matches!(
        e.kind(),
        UnexpectedEof
            | ConnectionReset
            | ConnectionAborted
            | BrokenPipe
            | TimedOut
            | WouldBlock
            | InvalidData
            | NotConnected
    )
}

/// Every line of both logs once. The order doesn't matter: each line carries
/// its time, and the log is sorted when it is read.
fn join_lines(ours: &[u8], theirs: &[u8]) -> Vec<u8> {
    let ours = String::from_utf8_lossy(ours);
    let theirs = String::from_utf8_lossy(theirs);
    let seen: HashSet<&str> = theirs.lines().collect();
    let more = ours.lines().filter(|l| !seen.contains(l));
    let mut out = String::new();
    for l in theirs.lines().chain(more).filter(|l| !l.is_empty()) {
        out.push_str(l);
        out.push('\n');
    }
    out.into_bytes()
}

/// The `meta.json` that was modified last, plus anything only the other has.
fn newer_meta(ours: &[u8], theirs: &[u8]) -> Vec<u8> {
    let read = |b: &[u8]| serde_json::from_slice::<Value>(b).ok();
    let (Some(Value::Object(a)), Some(Value::Object(b))) = (read(ours), read(theirs)) else {
        return theirs.to_vec();
    };
    let when = |m: &serde_json::Map<String, Value>| {
        let t = m.get("modified").and_then(Value::as_str);
        t.map(str::to_string)
    };
    let (mut new, old) = if when(&a) > when(&b) { (a, b) } else { (b, a) };
    for (k, v) in old {
        new.entry(k).or_insert(v);
    }
    let mut text = serde_json::to_string_pretty(&new).unwrap_or_default();
    text.push('\n');
    text.into_bytes()
}

/// How many files changed on this phone since the last sync.
pub fn unsynced(root: &Path, data: &Path) -> AppResult<usize> {
    let here = files::list(root, data)?;
    let base = Base::load(data).files;
    let nobody = Listing::default();
    let all: HashSet<&String> = here.files.keys().chain(base.keys()).collect();
    Ok(all
        .into_iter()
        .filter(|p| here.files.get(*p) != base.get(*p) && !is_private(p, &here, &nobody))
        .count())
}
