//! One encrypted file holding a whole workspace:
//!
//! ```text
//! "TANSU-LOCK-1\n"  memory:u32  passes:u32  salt:16  nonce:19   (header)
//! encrypted: { name_len:u32  kind:u8  mtime:u64  size:u64  name  bytes } … end
//! ```
//!
//! Numbers are little-endian. The header is authenticated with the data.

use std::fs::File;
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use sha2::{Digest, Sha256};

use crate::crypto::{derive_key, random, Cost, Key, Opener, Prefix, Sealer};

const MAGIC: &[u8; 13] = b"TANSU-LOCK-1\n";
const HEADER: usize = 13 + 4 + 4 + 16 + 19;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    End = 0,
    Dir = 1,
    File = 2,
    /// An autosave snapshot from the app-data folder.
    Snapshot = 3,
}

/// A password turned into a key, with what is needed to derive it again.
#[derive(Clone)]
pub struct Unlocked {
    salt: [u8; 16],
    cost: Cost,
    key: Key,
}

impl Unlocked {
    pub fn new(password: &str, cost: Cost) -> io::Result<Self> {
        let salt = random()?;
        let key = derive_key(password, &salt, cost).map_err(io::Error::other)?;
        Ok(Self { salt, cost, key })
    }

    /// The key for an existing archive. Fails if the password is wrong.
    pub fn for_archive(password: &str, archive: &Path) -> io::Result<Self> {
        let mut head = [0u8; HEADER];
        File::open(archive)?.read_exact(&mut head)?;
        let (salt, cost, _) = parse_header(&head)?;
        let key = derive_key(password, &salt, cost).map_err(io::Error::other)?;
        let me = Self { salt, cost, key };
        // Reading the first record proves the key.
        read_archive(archive, &me, |_, _, _, _| Ok(false))?;
        Ok(me)
    }
}

fn damaged(why: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, why.to_string())
}

fn parse_header(h: &[u8; HEADER]) -> io::Result<([u8; 16], Cost, Prefix)> {
    let int = |i: usize| u32::from_le_bytes([h[i], h[i + 1], h[i + 2], h[i + 3]]);
    let cost = Cost {
        memory: int(13),
        passes: int(17),
    };
    if &h[..13] != MAGIC || !cost.sane() {
        return Err(damaged("not a locked workspace file"));
    }
    let mut salt = [0; 16];
    salt.copy_from_slice(&h[21..37]);
    let mut prefix = [0; 19];
    prefix.copy_from_slice(&h[37..]);
    Ok((salt, cost, prefix))
}

pub struct Entry<'a> {
    pub kind: Kind,
    /// `/`-separated path inside the workspace (or the snapshots folder).
    pub name: &'a str,
    pub source: &'a Path,
}

/// Write the archive, then read it back and compare. Returns an error unless
/// every byte can be recovered.
pub fn write_archive(dest: &Path, key: &Unlocked, entries: &[Entry]) -> io::Result<()> {
    let prefix: Prefix = random()?;
    let mut head = Vec::with_capacity(HEADER);
    head.extend_from_slice(MAGIC);
    head.extend_from_slice(&key.cost.memory.to_le_bytes());
    head.extend_from_slice(&key.cost.passes.to_le_bytes());
    head.extend_from_slice(&key.salt);
    head.extend_from_slice(&prefix);

    let mut file = BufWriter::new(File::create(dest)?);
    file.write_all(&head)?;
    let mut out = Sealer::new(file, &key.key, prefix, &head);
    let mut hashes = Vec::new();
    for e in entries {
        let mut h = Sha256::new();
        if e.kind == Kind::Dir {
            write_head(&mut out, e.kind, e.name, 0, 0)?;
        } else {
            let mut f = File::open(e.source)?;
            let meta = f.metadata()?;
            let mtime = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_secs());
            write_head(&mut out, e.kind, e.name, mtime, meta.len())?;
            let copied = io::copy(&mut (&mut f).take(meta.len()), &mut Tee(&mut out, &mut h))?;
            if copied != meta.len() || f.read(&mut [0])? != 0 {
                return Err(io::Error::other(format!(
                    "{} changed while locking",
                    e.name
                )));
            }
        }
        hashes.push(h.finalize());
    }
    write_head(&mut out, Kind::End, "", 0, 0)?;
    out.finish()?.get_ref().sync_all()?;

    let mut i = 0;
    read_archive(dest, key, |_, name, _, data| {
        let mut h = Sha256::new();
        io::copy(data, &mut Tee(&mut io::sink(), &mut h))?;
        let same =
            entries.get(i).is_some_and(|e| e.name == name) && hashes.get(i) == Some(&h.finalize());
        i += 1;
        if same {
            Ok(true)
        } else {
            Err(damaged(&format!("{name} did not read back")))
        }
    })?;
    if i != hashes.len() {
        return Err(damaged("the archive is incomplete"));
    }
    Ok(())
}

/// Writes to one place and hashes on the way.
struct Tee<'a, W: Write>(&'a mut W, &'a mut Sha256);

impl<W: Write> Write for Tee<'_, W> {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        let n = self.0.write(b)?;
        self.1.update(&b[..n]);
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

fn write_head(
    out: &mut impl Write,
    kind: Kind,
    name: &str,
    mtime: u64,
    size: u64,
) -> io::Result<()> {
    out.write_all(&(name.len() as u32).to_le_bytes())?;
    out.write_all(&[kind as u8])?;
    out.write_all(&mtime.to_le_bytes())?;
    out.write_all(&size.to_le_bytes())?;
    out.write_all(name.as_bytes())
}

/// Calls `each(kind, name, mtime, data)` for every record until it returns false.
pub fn read_archive(
    path: &Path,
    key: &Unlocked,
    mut each: impl FnMut(Kind, &str, SystemTime, &mut dyn Read) -> io::Result<bool>,
) -> io::Result<()> {
    let mut file = BufReader::new(File::open(path)?);
    let mut head = [0u8; HEADER];
    file.read_exact(&mut head)?;
    let (_, _, prefix) = parse_header(&head)?;
    let mut input = Opener::new(file, &key.key, prefix, &head);
    loop {
        let mut h = [0u8; 21];
        input.read_exact(&mut h)?;
        let name_len = u32::from_le_bytes([h[0], h[1], h[2], h[3]]);
        let kind = match h[4] {
            0 => return Ok(()),
            1 => Kind::Dir,
            2 => Kind::File,
            3 => Kind::Snapshot,
            _ => return Err(damaged("made by a newer version of Tansu")),
        };
        let long = |i: usize| {
            let mut b = [0u8; 8];
            b.copy_from_slice(&h[i..i + 8]);
            u64::from_le_bytes(b)
        };
        let (mtime, size) = (long(5), long(13));
        if name_len > 32 * 1024 {
            return Err(damaged("the file is damaged"));
        }
        let mut name = vec![0u8; name_len as usize];
        input.read_exact(&mut name)?;
        let name = String::from_utf8(name).map_err(|_| damaged("the file is damaged"))?;
        let mut data = (&mut input).take(size);
        let when = UNIX_EPOCH + Duration::from_secs(mtime);
        if !each(kind, &name, when, &mut data)? {
            return Ok(());
        }
        // Skip what wasn't read, and notice a file that ends early.
        io::copy(&mut data, &mut io::sink())?;
        if data.limit() != 0 {
            return Err(damaged("the file is damaged"));
        }
    }
}
