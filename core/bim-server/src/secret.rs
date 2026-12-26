//! Random values, fingerprints of secrets, and the lock on the mailbox password.

use base64::Engine;
use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM};
use ring::rand::{SecureRandom, SystemRandom};
use std::io;
use std::path::Path;

pub fn random<const N: usize>() -> [u8; N] {
    let mut out = [0u8; N];
    SystemRandom::new().fill(&mut out).expect("the system gives random numbers");
    out
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// A secret no one can guess: 256 bits.
pub fn token() -> String {
    hex(&random::<32>())
}

/// A name for something, unlike any other: not a secret.
pub fn id() -> String {
    hex(&random::<8>())
}

/// A six-figure code, every one as likely as any other.
pub fn code() -> String {
    loop {
        let n = u32::from_le_bytes(random::<4>());
        // Values past the last whole million would favour the low codes.
        if n < 4_294_000_000 {
            return format!("{:06}", n % 1_000_000);
        }
    }
}

/// What is kept in place of a secret, so that reading the server's files does not give it away.
pub fn fingerprint(secret: &str) -> String {
    hex(ring::digest::digest(&ring::digest::SHA256, secret.as_bytes()).as_ref())
}

/// Whether two strings are the same, taking the same time wherever they differ.
pub fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Locks and unlocks what the server has to be able to read back: the mailbox password.
pub struct Vault(LessSafeKey);

impl Vault {
    /// The key comes from BIM_SECRET where it is set, or else from a file beside the data, made the first time.
    pub fn open(dir: &Path, given: Option<&str>) -> io::Result<Self> {
        let key: Vec<u8> = match given.filter(|g| !g.is_empty()) {
            Some(secret) => ring::digest::digest(&ring::digest::SHA256, secret.as_bytes()).as_ref().to_vec(),
            None => {
                let file = dir.join("server.key");
                match std::fs::read(&file) {
                    Ok(key) if key.len() == 32 => key,
                    Ok(_) => return Err(io::Error::other(format!("{} is not a key this server made", file.display()))),
                    Err(e) if e.kind() == io::ErrorKind::NotFound => {
                        let key = random::<32>();
                        write_private(&file, &key)?;
                        key.to_vec()
                    }
                    Err(e) => return Err(e),
                }
            }
        };
        Ok(Vault(LessSafeKey::new(UnboundKey::new(&AES_256_GCM, &key).map_err(|_| io::Error::other("the key is not usable"))?)))
    }

    pub fn lock(&self, text: &str) -> String {
        let nonce = random::<12>();
        let mut data = text.as_bytes().to_vec();
        self.0.seal_in_place_append_tag(Nonce::assume_unique_for_key(nonce), Aad::empty(), &mut data).expect("a short text can be sealed");
        base64::engine::general_purpose::STANDARD.encode([nonce.as_slice(), &data].concat())
    }

    pub fn unlock(&self, sealed: &str) -> Option<String> {
        let mut data = base64::engine::general_purpose::STANDARD.decode(sealed).ok()?;
        if data.len() < 12 {
            return None;
        }
        let rest = data.split_off(12);
        let nonce: [u8; 12] = data.try_into().ok()?;
        let mut rest = rest;
        let open = self.0.open_in_place(Nonce::assume_unique_for_key(nonce), Aad::empty(), &mut rest).ok()?;
        String::from_utf8(open.to_vec()).ok()
    }
}

/// Write a file only this user can read, beside its place and then moved there, so that a crash leaves no half file.
pub fn write_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    use std::io::Write;
    let temporary = path.with_extension(format!("{}.tmp", id()));
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(&temporary)?;
    let done = file.write_all(bytes).and_then(|()| file.sync_all()).and_then(|()| std::fs::rename(&temporary, path));
    if done.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    done
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_locked_opens_only_with_its_key() {
        let dir = std::env::temp_dir().join(format!("bim-vault-{}", id()));
        std::fs::create_dir_all(&dir).unwrap();
        let vault = Vault::open(&dir, None).unwrap();
        let sealed = vault.lock("pässword");
        assert!(!sealed.contains("ssword") && sealed != vault.lock("pässword"));
        assert_eq!(Vault::open(&dir, None).unwrap().unlock(&sealed).as_deref(), Some("pässword"));
        assert_eq!(Vault::open(&dir, Some("other")).unwrap().unlock(&sealed), None);
        assert!(vault.unlock("x").is_none() && vault.unlock("").is_none());
        let c = code();
        assert!(c.len() == 6 && c.bytes().all(|b| b.is_ascii_digit()));
        assert!(same("abc", "abc") && !same("abc", "abd") && !same("abc", "ab"));
        let _ = std::fs::remove_dir_all(dir);
    }
}
