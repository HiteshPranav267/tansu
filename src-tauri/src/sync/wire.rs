//! The encrypted connection between phone and computer.
//!
//! Both ends already share a secret: the device key from pairing, or, for
//! pairing itself, the short code on the computer's screen (stretched with
//! Argon2). Each connection mixes it with fresh random numbers from both ends
//! into two new keys, one per direction, so recorded traffic can't be
//! replayed. Every message is encrypted and numbered (XChaCha20-Poly1305);
//! one that was changed, repeated or left out fails to open and ends the
//! connection. Knowing the secret is the only login there is.

use std::io::{self, Read, Write};

use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use serde::de::DeserializeOwned;
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::crypto::{derive_key, random, Cost, Key};

const MAGIC: &[u8; 8] = b"TANSUSY1";
/// The file list of a big vault is the largest message.
const MAX_MESSAGE: usize = 32 * 1024 * 1024;

pub type DeviceId = [u8; 16];

/// How a connection proves itself.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Mode {
    Pair,
    Device(DeviceId),
}

/// HMAC-SHA256 (RFC 2104), used to make keys out of keys.
fn hmac(key: &Key, parts: &[&[u8]]) -> Key {
    let pad = |x: u8| {
        let mut block = [x; 64];
        for (b, k) in block.iter_mut().zip(key) {
            *b ^= k;
        }
        block
    };
    let mut inner = Sha256::new();
    inner.update(pad(0x36));
    for p in parts {
        inner.update(p);
    }
    let mut outer = Sha256::new();
    outer.update(pad(0x5c));
    outer.update(inner.finalize());
    outer.finalize().into()
}

/// What both ends know after the first two (unencrypted) messages.
pub struct Nonces {
    phone: [u8; 32],
    computer: [u8; 32],
}

impl Nonces {
    /// The secret for pairing. Argon2 makes each guess at the code slow.
    pub fn code_key(&self, code: &str, cost: Cost) -> io::Result<Key> {
        let mix = hmac(&self.phone, &[b"pair", &self.computer]);
        let mut salt = [0; 16];
        salt.copy_from_slice(&mix[..16]);
        derive_key(code, &salt, cost).map_err(io::Error::other)
    }
}

/// The phone's side of the first exchange.
pub fn hello<S: Read + Write>(s: &mut S, mode: Mode) -> io::Result<Nonces> {
    let phone: [u8; 32] = random()?;
    let mut m = MAGIC.to_vec();
    let (kind, id) = match mode {
        Mode::Pair => (0, [0; 16]),
        Mode::Device(id) => (1, id),
    };
    m.push(kind);
    m.extend_from_slice(&id);
    m.extend_from_slice(&phone);
    s.write_all(&m)?;
    s.flush()?;
    let mut computer = [0; 32];
    s.read_exact(&mut computer)?;
    Ok(Nonces { phone, computer })
}

/// The computer's side.
pub fn welcome<S: Read + Write>(s: &mut S) -> io::Result<(Mode, Nonces)> {
    let mut m = [0u8; 8 + 1 + 16 + 32];
    s.read_exact(&mut m)?;
    if &m[..8] != MAGIC {
        return Err(bad("not a Tansu phone, or a different version of the app"));
    }
    let mut id = [0; 16];
    id.copy_from_slice(&m[9..25]);
    let mut phone = [0; 32];
    phone.copy_from_slice(&m[25..]);
    let mode = match m[8] {
        0 => Mode::Pair,
        1 => Mode::Device(id),
        _ => return Err(bad("unknown kind of connection")),
    };
    let computer: [u8; 32] = random()?;
    s.write_all(&computer)?;
    s.flush()?;
    Ok((mode, Nonces { phone, computer }))
}

fn bad(why: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, why)
}

struct Direction {
    cipher: XChaCha20Poly1305,
    n: u64,
}

impl Direction {
    fn new(secret: &Key, label: &[u8], nonces: &Nonces) -> Self {
        let key = hmac(secret, &[label, &nonces.phone, &nonces.computer]);
        Self {
            cipher: XChaCha20Poly1305::new(&key.into()),
            n: 0,
        }
    }
    /// The message's number. Keys are new for every connection, so a counter
    /// never repeats under the same key.
    fn nonce(&mut self) -> XNonce {
        let mut b = [0u8; 24];
        b[..8].copy_from_slice(&self.n.to_le_bytes());
        self.n += 1;
        XNonce::from(b)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum End {
    Phone,
    Computer,
}

/// An encrypted connection that carries messages: a JSON part and raw bytes.
pub struct Link<S> {
    stream: S,
    send: Direction,
    receive: Direction,
}

impl<S: Read + Write> Link<S> {
    pub fn new(stream: S, secret: &Key, nonces: &Nonces, end: End) -> Self {
        let up = Direction::new(secret, b"phone to computer", nonces);
        let down = Direction::new(secret, b"computer to phone", nonces);
        let (send, receive) = match end {
            End::Phone => (up, down),
            End::Computer => (down, up),
        };
        Self {
            stream,
            send,
            receive,
        }
    }

    pub fn send(&mut self, message: &impl Serialize, bytes: &[u8]) -> io::Result<()> {
        let json = serde_json::to_vec(message)?;
        let mut plain = Vec::with_capacity(4 + json.len() + bytes.len());
        plain.extend_from_slice(&(json.len() as u32).to_le_bytes());
        plain.extend_from_slice(&json);
        plain.extend_from_slice(bytes);
        if plain.len() > MAX_MESSAGE {
            return Err(bad("message too long"));
        }
        let nonce = self.send.nonce();
        let sealed = self
            .send
            .cipher
            .encrypt(&nonce, plain.as_slice())
            .map_err(|_| bad("encryption failed"))?;
        self.stream
            .write_all(&(sealed.len() as u32).to_le_bytes())?;
        self.stream.write_all(&sealed)?;
        self.stream.flush()
    }

    pub fn receive<T: DeserializeOwned>(&mut self) -> io::Result<(T, Vec<u8>)> {
        let mut len = [0; 4];
        self.stream.read_exact(&mut len)?;
        let len = u32::from_le_bytes(len) as usize;
        if len > MAX_MESSAGE + 16 {
            return Err(bad("message too long"));
        }
        // Grows as data arrives: a stranger can't make us set aside 32 MB
        // with four bytes.
        let mut sealed = Vec::new();
        (&mut self.stream)
            .take(len as u64)
            .read_to_end(&mut sealed)?;
        if sealed.len() != len {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        let nonce = self.receive.nonce();
        let mut plain = self
            .receive
            .cipher
            .decrypt(&nonce, sealed.as_slice())
            .map_err(|_| bad("the message could not be opened"))?;
        let head = plain.get(..4).ok_or_else(|| bad("short message"))?;
        let json = u32::from_le_bytes([head[0], head[1], head[2], head[3]]) as usize;
        let message = plain
            .get(4..4usize.saturating_add(json))
            .ok_or_else(|| bad("short message"))?;
        let message = serde_json::from_slice(message)?;
        Ok((message, plain.split_off(4 + json)))
    }
}

impl Link<std::net::TcpStream> {
    /// How long to wait for the other end.
    pub fn patience(&self, t: std::time::Duration) -> io::Result<()> {
        self.stream.set_read_timeout(Some(t))
    }
}

/// Letters and digits that can't be mistaken for one another (Crockford's).
const CODE: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// A pairing code like `7KQ2M-X04TD`: 50 random bits.
pub fn new_code() -> io::Result<String> {
    let r: [u8; 10] = random()?;
    let mut s: String = r.iter().map(|b| CODE[(b & 31) as usize] as char).collect();
    s.insert(5, '-');
    Ok(s)
}

/// The code as typed, forgiving small letters, spaces and look-alikes.
pub fn read_code(typed: &str) -> String {
    typed
        .to_uppercase()
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| match c {
            'O' => '0',
            'I' | 'L' => '1',
            c => c,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sync::hex;
    use std::io::Cursor;

    #[test]
    fn hmac_matches_rfc_4231() {
        // Test case 1: the key is 20 bytes of 0x0b (shorter keys are padded
        // with zeros, so a 32-byte array works the same).
        let mut key = [0u8; 32];
        key[..20].fill(0x0b);
        assert_eq!(
            hex(&hmac(&key, &[b"Hi ", b"There"])),
            "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7"
        );
    }

    fn nonces() -> Nonces {
        Nonces {
            phone: [1; 32],
            computer: [2; 32],
        }
    }

    /// What the phone would put on the wire for two messages.
    fn recorded(key: &Key) -> Vec<u8> {
        let mut l = Link::new(Cursor::new(Vec::new()), key, &nonces(), End::Phone);
        l.send(&"one", b"abc").unwrap();
        l.send(&"two", b"").unwrap();
        l.stream.into_inner()
    }
    fn reader(data: Vec<u8>, key: &Key, end: End) -> Link<Cursor<Vec<u8>>> {
        Link::new(Cursor::new(data), key, &nonces(), end)
    }

    #[test]
    fn messages_arrive_once_in_order_and_unchanged() {
        let key = [9; 32];
        let data = recorded(&key);
        let mut l = reader(data.clone(), &key, End::Computer);
        assert_eq!(
            l.receive::<String>().unwrap(),
            ("one".into(), b"abc".to_vec())
        );
        assert_eq!(l.receive::<String>().unwrap(), ("two".into(), vec![]));
        assert!(l.receive::<String>().is_err());

        // The wrong secret, or the phone's own message sent back to it.
        assert!(reader(data.clone(), &[8; 32], End::Computer)
            .receive::<String>()
            .is_err());
        assert!(reader(data.clone(), &key, End::Phone)
            .receive::<String>()
            .is_err());

        // One bit changed, and the first message left out.
        let mut bad = data.clone();
        bad[10] ^= 1;
        assert!(reader(bad, &key, End::Computer)
            .receive::<String>()
            .is_err());
        let first = 4 + u32::from_le_bytes(data[..4].try_into().unwrap()) as usize;
        assert!(reader(data[first..].to_vec(), &key, End::Computer)
            .receive::<String>()
            .is_err());
    }

    #[test]
    fn codes_survive_careless_typing() {
        let code = new_code().unwrap();
        assert_eq!(code.len(), 11);
        assert_eq!(
            read_code(&code.to_lowercase().replace('-', " ")),
            read_code(&code)
        );
        assert_eq!(read_code("o1il-abc"), "0111ABC");
    }
}
