//! The little cryptography Tansu needs, on top of well-known crates:
//! Argon2id turns a password into a key, XChaCha20-Poly1305 encrypts and
//! detects any change to the data.
//!
//! Long data is cut into chunks (the "STREAM" construction). Each chunk's
//! nonce holds its number and whether it is the last, so chunks can't be
//! reordered, dropped or cut off without the reader noticing.

use std::io::{self, Read, Write};

use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};

pub type Key = [u8; 32];
/// Random part of the nonce; 4 bytes of counter and 1 "last" byte follow.
pub type Prefix = [u8; 19];

const CHUNK: usize = 256 * 1024;
const TAG: usize = 16;

pub fn random<const N: usize>() -> io::Result<[u8; N]> {
    let mut b = [0u8; N];
    getrandom::fill(&mut b).map_err(|e| io::Error::other(e.to_string()))?;
    Ok(b)
}

/// Argon2id cost: memory in KiB, passes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cost {
    pub memory: u32,
    pub passes: u32,
}

impl Cost {
    /// 64 MiB and 3 passes: a fraction of a second on a laptop.
    pub const NORMAL: Cost = Cost {
        memory: 64 * 1024,
        passes: 3,
    };

    /// Values read from a file: refuse ones that would hang the app.
    pub fn sane(self) -> bool {
        (8..=1024 * 1024).contains(&self.memory) && (1..=16).contains(&self.passes)
    }
}

pub fn derive_key(password: &str, salt: &[u8; 16], cost: Cost) -> Result<Key, String> {
    let params = Params::new(cost.memory, cost.passes, 1, Some(32)).map_err(|e| e.to_string())?;
    let mut key = [0u8; 32];
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(password.as_bytes(), salt, &mut key)
        .map_err(|e| e.to_string())?;
    Ok(key)
}

fn nonce(prefix: &Prefix, n: u32, last: bool) -> XNonce {
    let mut b = [0u8; 24];
    b[..19].copy_from_slice(prefix);
    b[19..23].copy_from_slice(&n.to_be_bytes());
    b[23] = u8::from(last);
    XNonce::from(b)
}

/// Encrypts everything written to it. Call `finish` at the end.
pub struct Sealer<W: Write> {
    out: W,
    cipher: XChaCha20Poly1305,
    prefix: Prefix,
    aad: Vec<u8>,
    n: u32,
    buf: Vec<u8>,
}

impl<W: Write> Sealer<W> {
    /// `aad` (the file header) is not secret, but is protected from changes.
    /// `prefix` must be fresh random bytes for every use of the same key.
    pub fn new(out: W, key: &Key, prefix: Prefix, aad: &[u8]) -> Self {
        Self {
            out,
            cipher: XChaCha20Poly1305::new(&(*key).into()),
            prefix,
            aad: aad.to_vec(),
            n: 0,
            buf: Vec::with_capacity(CHUNK),
        }
    }

    fn emit(&mut self, last: bool) -> io::Result<()> {
        let payload = Payload {
            msg: &self.buf,
            aad: &self.aad,
        };
        let sealed = self
            .cipher
            .encrypt(&nonce(&self.prefix, self.n, last), payload)
            .map_err(|_| io::Error::other("encryption failed"))?;
        self.out.write_all(&sealed)?;
        self.buf.clear();
        self.n = self
            .n
            .checked_add(1)
            .ok_or_else(|| io::Error::other("too much data"))?;
        Ok(())
    }

    pub fn finish(mut self) -> io::Result<W> {
        self.emit(true)?;
        self.out.flush()?;
        Ok(self.out)
    }
}

impl<W: Write> Write for Sealer<W> {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        if data.is_empty() {
            return Ok(0);
        }
        // A full buffer is only written once more data arrives, so the last
        // chunk is always written by `finish`.
        if self.buf.len() == CHUNK {
            self.emit(false)?;
        }
        let n = data.len().min(CHUNK - self.buf.len());
        self.buf.extend_from_slice(&data[..n]);
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// The reverse of `Sealer`. Any change to the data gives an error.
pub struct Opener<R: Read> {
    input: R,
    cipher: XChaCha20Poly1305,
    prefix: Prefix,
    aad: Vec<u8>,
    n: u32,
    /// Encrypted bytes read ahead, to see whether a chunk is the last one.
    ahead: Vec<u8>,
    plain: Vec<u8>,
    at: usize,
    done: bool,
}

impl<R: Read> Opener<R> {
    pub fn new(input: R, key: &Key, prefix: Prefix, aad: &[u8]) -> Self {
        Self {
            input,
            cipher: XChaCha20Poly1305::new(&(*key).into()),
            prefix,
            aad: aad.to_vec(),
            n: 0,
            ahead: Vec::new(),
            plain: Vec::new(),
            at: 0,
            done: false,
        }
    }

    fn next_chunk(&mut self) -> io::Result<()> {
        let want = CHUNK + TAG + 1 - self.ahead.len();
        (&mut self.input)
            .take(want as u64)
            .read_to_end(&mut self.ahead)?;
        let last = self.ahead.len() <= CHUNK + TAG;
        let rest = self.ahead.split_off(self.ahead.len().min(CHUNK + TAG));
        let sealed = std::mem::replace(&mut self.ahead, rest);
        let payload = Payload {
            msg: &sealed,
            aad: &self.aad,
        };
        self.plain = self
            .cipher
            .decrypt(&nonce(&self.prefix, self.n, last), payload)
            .map_err(|_| {
                let why = "wrong password, or the file is damaged";
                io::Error::new(io::ErrorKind::InvalidData, why)
            })?;
        self.at = 0;
        self.n = self.n.wrapping_add(1);
        self.done = last;
        Ok(())
    }
}

impl<R: Read> Read for Opener<R> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        while self.at == self.plain.len() {
            if self.done {
                return Ok(0);
            }
            self.next_chunk()?;
        }
        let n = out.len().min(self.plain.len() - self.at);
        out[..n].copy_from_slice(&self.plain[self.at..self.at + n]);
        self.at += n;
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seal(data: &[u8], key: &Key) -> Vec<u8> {
        let mut s = Sealer::new(Vec::new(), key, [7; 19], b"head");
        s.write_all(data).unwrap();
        s.finish().unwrap()
    }
    fn open(data: &[u8], key: &Key, aad: &[u8]) -> io::Result<Vec<u8>> {
        let mut out = Vec::new();
        Opener::new(data, key, [7; 19], aad).read_to_end(&mut out)?;
        Ok(out)
    }

    #[test]
    fn sealed_data_comes_back_for_every_length_around_a_chunk() {
        let key = [3; 32];
        for len in [0, 1, CHUNK - 1, CHUNK, CHUNK + 1, 2 * CHUNK, 2 * CHUNK + 5] {
            let data: Vec<u8> = (0..len).map(|i| (i % 251) as u8).collect();
            let sealed = seal(&data, &key);
            assert_eq!(open(&sealed, &key, b"head").unwrap(), data, "{len}");
        }
    }

    #[test]
    fn any_change_is_noticed() {
        let key = [3; 32];
        let data = vec![9u8; 2 * CHUNK + 5];
        let sealed = seal(&data, &key);
        assert!(open(&sealed, &[4; 32], b"head").is_err());
        assert!(open(&sealed, &key, b"Head").is_err());
        // One bit flipped, cut after a whole chunk, and two chunks swapped.
        let mut bad = sealed.clone();
        bad[CHUNK + 100] ^= 1;
        assert!(open(&bad, &key, b"head").is_err());
        assert!(open(&sealed[..CHUNK + TAG], &key, b"head").is_err());
        assert!(open(&[], &key, b"head").is_err());
        let c = CHUNK + TAG;
        let swapped = [&sealed[c..2 * c], &sealed[..c], &sealed[2 * c..]].concat();
        assert!(open(&swapped, &key, b"head").is_err());
    }

    #[test]
    fn keys_depend_on_password_and_salt() {
        let cost = Cost {
            memory: 64,
            passes: 1,
        };
        let k = derive_key("pass", &[1; 16], cost).unwrap();
        assert_eq!(k, derive_key("pass", &[1; 16], cost).unwrap());
        assert_ne!(k, derive_key("Pass", &[1; 16], cost).unwrap());
        assert_ne!(k, derive_key("pass", &[2; 16], cost).unwrap());
    }
}
