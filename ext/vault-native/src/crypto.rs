//! The vault's cryptography: AES-256-GCM boxes and the key Argon2id makes
//! of the password.

use aes_gcm::{
    Aes256Gcm, KeyInit, Nonce,
    aead::{Aead, Payload},
};
use argon2::{Algorithm, Argon2, Params, Version};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

/// A 256-bit key, wiped when dropped.
pub type Key = Zeroizing<[u8; 32]>;

const NONCE: usize = 12;

/// Fills an array from the system's random generator.
pub fn random<const N: usize>() -> [u8; N] {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).expect("the system has a random generator");
    bytes
}

/// A new random key.
pub fn new_key() -> Key {
    Zeroizing::new(random())
}

/// Encrypts `plain`: a random nonce, then the ciphertext and its tag.
/// `context` names what the box holds, so one box never opens as another.
pub fn seal(key: &[u8; 32], context: &str, plain: &[u8]) -> Vec<u8> {
    let nonce: [u8; NONCE] = random();
    let sealed = Aes256Gcm::new(key.into())
        .encrypt(&Nonce::from(nonce), Payload { msg: plain, aad: context.as_bytes() })
        .expect("a vault is far below AES-GCM's size limit");
    [&nonce[..], &sealed].concat()
}

/// Opens a box of [`seal`]; `None` for another key, another context or a
/// changed box.
pub fn open(key: &[u8; 32], context: &str, sealed: &[u8]) -> Option<Zeroizing<Vec<u8>>> {
    let (nonce, sealed) = sealed.split_at_checked(NONCE)?;
    let nonce: [u8; NONCE] = nonce.try_into().ok()?;
    Aes256Gcm::new(key.into())
        .decrypt(&Nonce::from(nonce), Payload { msg: sealed, aad: context.as_bytes() })
        .ok()
        .map(Zeroizing::new)
}

/// How a password becomes a key: Argon2id's costs and the salt, kept beside
/// the vault so the costs can grow in later versions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Kdf {
    memory_kib: u32,
    passes: u32,
    salt: String,
}

impl Kdf {
    /// A new salt, with OWASP's stronger Argon2id costs.
    pub fn new() -> Self {
        Kdf {
            memory_kib: if cfg!(test) { 64 } else { 47_104 },
            passes: if cfg!(test) { 1 } else { 3 },
            salt: to_base64(&random::<16>()),
        }
    }

    /// The key of `password`; `None` when the stored costs are impossible.
    pub fn derive(&self, password: &str) -> Option<Key> {
        // A damaged file must not make the app allocate without bound.
        if self.memory_kib > 262_144 || self.passes > 16 {
            return None;
        }
        let params = Params::new(self.memory_kib, self.passes, 1, Some(32)).ok()?;
        let mut key = Zeroizing::new([0; 32]);
        Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
            .hash_password_into(password.as_bytes(), &from_base64(&self.salt)?, &mut key[..])
            .ok()?;
        Some(key)
    }
}

pub fn to_base64(bytes: &[u8]) -> String {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

pub fn from_base64(text: &str) -> Option<Vec<u8>> {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.decode(text).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_box_opens_only_with_its_key_and_context() {
        let key = new_key();
        let sealed = seal(&key, "data", b"secret");
        assert_eq!(open(&key, "data", &sealed).unwrap().as_slice(), b"secret");
        assert!(open(&key, "other", &sealed).is_none());
        assert!(open(&new_key(), "data", &sealed).is_none());
        let mut changed = sealed.clone();
        *changed.last_mut().unwrap() ^= 1;
        assert!(open(&key, "data", &changed).is_none());
        assert!(open(&key, "data", &sealed[..5]).is_none());
        // Two boxes of the same text differ.
        assert_ne!(sealed, seal(&key, "data", b"secret"));
    }

    #[test]
    fn a_password_makes_one_key_per_salt() {
        let kdf = Kdf::new();
        assert_eq!(kdf.derive("correct horse"), kdf.derive("correct horse"));
        assert_ne!(kdf.derive("correct horse"), kdf.derive("wrong horse"));
        assert_ne!(kdf.derive("correct horse"), Kdf::new().derive("correct horse"));
    }
}
