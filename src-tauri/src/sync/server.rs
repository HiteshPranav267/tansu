//! The computer's end: waits for the phone and does what it asks, but only
//! inside the open vault and only after the connection has proved itself.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use super::wire::{new_code, read_code, welcome, DeviceId, End, Link, Mode};
use super::{files, from_hex, hex, Reply, Request};
use crate::clock::now_iso;
use crate::crypto::{random, Cost, Key};
use crate::error::{AppError, AppResult};
use crate::fsutil::write_atomic;

/// Largest piece of a file in one message.
pub const CHUNK: usize = 1024 * 1024;
const CODE_LIFE: Duration = Duration::from_secs(5 * 60);
/// Tries before the code on the screen is thrown away.
const MAX_TRIES: u32 = 5;
const MAX_CONNECTIONS: usize = 4;

/// A phone that was paired with this computer.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    pub id: String,
    pub name: String,
    /// The vault it was paired with. Its list of synced files is about that
    /// one, so it may not sync with another.
    pub vault: String,
    pub paired: String,
    pub last_sync: Option<String>,
    key: String,
}

struct Pairing {
    code: String,
    until: Instant,
    tries: u32,
}

type VaultFn = dyn Fn() -> Option<PathBuf> + Send + Sync;

/// Shared by the listening thread and every connection.
struct Desk {
    data_dir: PathBuf,
    /// The open vault, asked anew for every request.
    vault: Box<VaultFn>,
    /// Called when a phone pairs or finishes a sync.
    changed: Box<dyn Fn() + Send + Sync>,
    pairing: Mutex<Option<Pairing>>,
    busy: AtomicUsize,
    stop: AtomicBool,
    cost: Cost,
}

/// Listens for as long as it is kept; dropping it turns sync off.
pub struct Server {
    pub port: u16,
    desk: Arc<Desk>,
}

impl Drop for Server {
    fn drop(&mut self) {
        self.desk.stop.store(true, Ordering::Relaxed);
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Server {
    pub fn start(
        at: (Ipv4Addr, u16),
        data_dir: PathBuf,
        cost: Cost,
        vault: impl Fn() -> Option<PathBuf> + Send + Sync + 'static,
        changed: impl Fn() + Send + Sync + 'static,
    ) -> io::Result<Self> {
        let listener = TcpListener::bind(at)?;
        let port = listener.local_addr()?.port();
        // Looking now and then lets the thread end when sync is turned off.
        listener.set_nonblocking(true)?;
        let desk = Arc::new(Desk {
            data_dir,
            vault: Box::new(vault),
            changed: Box::new(changed),
            pairing: Mutex::default(),
            busy: AtomicUsize::new(0),
            stop: AtomicBool::new(false),
            cost,
        });
        let d = desk.clone();
        std::thread::spawn(move || {
            while !d.stop.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, from)) => greet(&d, stream, from),
                    Err(_) => std::thread::sleep(Duration::from_millis(200)),
                }
            }
        });
        Ok(Self { port, desk })
    }

    /// A new code to show on the screen. The old one stops working.
    pub fn new_code(&self) -> io::Result<String> {
        let code = new_code()?;
        *lock(&self.desk.pairing) = Some(Pairing {
            code: read_code(&code),
            until: Instant::now() + CODE_LIFE,
            tries: 0,
        });
        Ok(code)
    }
}

/// Only neighbours: home and office networks, and VPNs such as Tailscale.
fn is_local(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let [a, b, ..] = v4.octets();
            v4.is_private()
                || v4.is_loopback()
                || v4.is_link_local()
                || (a == 100 && (64..128).contains(&b))
        }
        IpAddr::V6(v6) => v6.is_loopback(),
    }
}

fn greet(desk: &Arc<Desk>, stream: TcpStream, from: SocketAddr) {
    if !is_local(from.ip()) || desk.busy.load(Ordering::Relaxed) >= MAX_CONNECTIONS {
        return; // dropping the stream closes it
    }
    desk.busy.fetch_add(1, Ordering::Relaxed);
    let desk = desk.clone();
    std::thread::spawn(move || {
        if let Err(e) = attend(&desk, stream) {
            if e.kind() != io::ErrorKind::UnexpectedEof {
                eprintln!("phone sync: {e}");
            }
        }
        desk.busy.fetch_sub(1, Ordering::Relaxed);
    });
}

fn attend(desk: &Desk, mut stream: TcpStream) -> io::Result<()> {
    stream.set_nonblocking(false)?;
    stream.set_nodelay(true)?;
    stream.set_write_timeout(Some(Duration::from_secs(30)))?;
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    let (mode, nonces) = welcome(&mut stream)?;
    match mode {
        Mode::Pair => {
            let Some(code) = desk.take_try() else {
                return Ok(());
            };
            let key = nonces.code_key(&code, desk.cost)?;
            let mut link = Link::new(stream, &key, &nonces, End::Computer);
            // A wrong code ends here: the first message doesn't open.
            let (request, _) = link.receive::<Request>()?;
            let Request::Pair { name } = request else {
                return Ok(());
            };
            // Good for one phone only, and only if it is still the code.
            if lock(&desk.pairing).take_if(|p| p.code == code).is_none() {
                return Ok(());
            }
            let reply = desk.pair(&name).unwrap_or_else(refused);
            link.send(&reply, &[])?;
            (desk.changed)();
            Ok(())
        }
        Mode::Device(id) => {
            let Some((device, key)) = desk.device(&id) else {
                return Ok(());
            };
            let mut link = Link::new(stream, &key, &nonces, End::Computer);
            let mut visit = Visit {
                desk,
                device,
                incoming: None,
                listed: false,
            };
            loop {
                let (request, bytes) = link.receive::<Request>()?;
                // Forgotten or turned off half way: stop at once.
                if desk.stop.load(Ordering::Relaxed) || desk.device(&id).is_none() {
                    return Ok(());
                }
                let (reply, body) = visit
                    .answer(request, &bytes)
                    .unwrap_or_else(|e| (refused(e), Vec::new()));
                link.send(&reply, &body)?;
                // It has proved itself; phones can be slow.
                link.patience(Duration::from_secs(60))?;
            }
        }
    }
}

fn refused(e: AppError) -> Reply {
    Reply::Refused { why: e.to_string() }
}

// ---- Paired phones, kept in the app-data folder ----

/// Held while `phones.json` is read and written again, so a connection that
/// is just ending can't bring back a phone that was forgotten meanwhile.
static PHONES_FILE: Mutex<()> = Mutex::new(());

fn devices_file(data_dir: &Path) -> PathBuf {
    data_dir.join("sync").join("phones.json")
}

pub fn devices(data_dir: &Path) -> Vec<Device> {
    fs::read(devices_file(data_dir))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn save_devices(data_dir: &Path, all: &[Device]) -> AppResult<()> {
    write_atomic(&devices_file(data_dir), &serde_json::to_vec_pretty(all)?)?;
    Ok(())
}

/// Forget a phone: it can't connect any more.
pub fn forget(data_dir: &Path, id: &str) -> AppResult<()> {
    let _guard = lock(&PHONES_FILE);
    let mut all = devices(data_dir);
    all.retain(|d| d.id != id);
    save_devices(data_dir, &all)
}

impl Desk {
    /// The code, if one is on the screen and has tries left. The try counts
    /// before its slow check, so many connections at once don't get more.
    fn take_try(&self) -> Option<String> {
        let mut guard = lock(&self.pairing);
        let p = guard.as_mut()?;
        if p.until < Instant::now() || p.tries >= MAX_TRIES {
            *guard = None;
            return None;
        }
        p.tries += 1;
        Some(p.code.clone())
    }

    fn device(&self, id: &DeviceId) -> Option<(Device, Key)> {
        let _guard = lock(&PHONES_FILE);
        let id = hex(id);
        let d = devices(&self.data_dir).into_iter().find(|d| d.id == id)?;
        let key = from_hex::<32>(&d.key)?;
        Some((d, key))
    }

    fn pair(&self, name: &str) -> AppResult<Reply> {
        let vault = (self.vault)().ok_or(AppError::NoVault)?;
        let (id, key) = (random::<16>()?, random::<32>()?);
        let name: String = name.chars().filter(|c| !c.is_control()).take(40).collect();
        let _guard = lock(&PHONES_FILE);
        let mut all = devices(&self.data_dir);
        all.push(Device {
            id: hex(&id),
            name,
            vault: vault.display().to_string(),
            paired: now_iso(),
            last_sync: None,
            key: hex(&key),
        });
        save_devices(&self.data_dir, &all)?;
        Ok(Reply::Paired {
            device: hex(&id),
            key: hex(&key),
            computer: computer_name(),
        })
    }

    fn synced(&self, id: &str) {
        let _guard = lock(&PHONES_FILE);
        let mut all = devices(&self.data_dir);
        if let Some(d) = all.iter_mut().find(|d| d.id == id) {
            d.last_sync = Some(now_iso());
            let _ = save_devices(&self.data_dir, &all);
        }
    }
}

/// A file on its way in. Whatever is left of it goes when this is dropped.
struct Incoming {
    path: String,
    staged: PathBuf,
    size: u64,
}

impl Drop for Incoming {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.staged);
    }
}

/// One connection of a paired phone.
struct Visit<'a> {
    desk: &'a Desk,
    device: Device,
    incoming: Option<Incoming>,
    listed: bool,
}

impl Drop for Visit<'_> {
    fn drop(&mut self) {
        if self.listed {
            self.desk.synced(&self.device.id);
            (self.desk.changed)();
        }
    }
}

impl Visit<'_> {
    fn answer(&mut self, request: Request, bytes: &[u8]) -> AppResult<(Reply, Vec<u8>)> {
        let root = (self.desk.vault)().ok_or(AppError::NoVault)?;
        if root.display().to_string() != self.device.vault {
            return Err(AppError::Other(format!(
                "the computer has another vault open; open {} there to sync",
                self.device.vault
            )));
        }
        let data = &self.desk.data_dir;
        let done = || Ok((Reply::Done, Vec::new()));
        match request {
            Request::Pair { .. } => Err(AppError::Other("already paired".into())),
            Request::List => {
                self.listed = true;
                Ok((Reply::Files(files::list(&root, data)?), Vec::new()))
            }
            Request::Get { path, offset } => {
                check_shared(&root, &path)?;
                let mut f = File::open(files::place(&root, &path)?)?;
                let size = f.metadata()?.len();
                f.seek(SeekFrom::Start(offset))?;
                let mut body = Vec::new();
                f.take(CHUNK as u64).read_to_end(&mut body)?;
                Ok((Reply::Chunk { size }, body))
            }
            Request::Put {
                path,
                offset,
                last,
                hash,
                expected,
            } => {
                check_shared(&root, &path)?;
                check_writable(&path)?;
                files::place(&root, &path)?;
                if offset == 0 {
                    self.incoming = Some(Incoming {
                        path: path.clone(),
                        staged: files::staging(&root)?,
                        size: 0,
                    });
                }
                let file = self
                    .incoming
                    .as_mut()
                    .filter(|f| f.path == path && f.size == offset)
                    .ok_or_else(|| AppError::Other(format!("{path}: pieces out of order")))?;
                OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(&file.staged)?
                    .write_all(bytes)?;
                file.size += bytes.len() as u64;
                if last {
                    files::store(&root, data, &path, &file.staged, &hash, expected.as_deref())?;
                    self.incoming = None;
                }
                done()
            }
            Request::Delete { path, expected } => {
                check_shared(&root, &path)?;
                check_writable(&path)?;
                files::discard(&root, &path, &expected)?;
                done()
            }
        }
    }
}

/// The plain files of a workspace with a password stay on the computer, even
/// if the phone asks for them by name.
fn check_shared(root: &Path, path: &str) -> AppResult<()> {
    let ws = path.split('/').next().unwrap_or_default().to_lowercase();
    let mut private = crate::locking::protected(root).into_iter();
    match private.find(|p| p.to_lowercase() == ws) {
        Some(p) => Err(AppError::Other(format!("{p} has a password"))),
        None => Ok(()),
    }
}

/// Engine files name the programs this computer runs; a phone may not add any.
fn check_writable(path: &str) -> AppResult<()> {
    if path.to_lowercase().starts_with(".tansu/engines") {
        return Err(AppError::Other("engines are set up on the computer".into()));
    }
    Ok(())
}

fn computer_name() -> String {
    std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_else(|_| "Computer".into())
}

/// This computer's address on the local network. "Connecting" a UDP socket
/// sends nothing; it only makes the system pick the network it would use.
pub fn local_address() -> Option<String> {
    let s = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    s.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).ok()?;
    let ip = s.local_addr().ok()?.ip();
    (!ip.is_unspecified() && !ip.is_loopback()).then(|| ip.to_string())
}
