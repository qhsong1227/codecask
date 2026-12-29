//! Time-based one-time passwords: RFC 6238 over RFC 4226, and the Base32
//! (RFC 4648) secrets are written in.

use hmac::{Hmac, KeyInit, Mac};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

/// The hash a code is made with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Algorithm {
    Sha1,
    Sha256,
    Sha512,
}

/// Decodes a Base32 secret as people type and services print it: any case,
/// with spaces, dashes and padding ignored. `None` for anything else,
/// an empty secret included.
pub fn decode_secret(text: &str) -> Option<Zeroizing<Vec<u8>>> {
    let mut out = Zeroizing::new(Vec::with_capacity(text.len() * 5 / 8 + 1));
    let (mut buffer, mut bits) = (0_u32, 0_u32);
    let mut ended = false;
    for c in text.chars() {
        let value = match c.to_ascii_uppercase() {
            c @ 'A'..='Z' => c as u32 - 'A' as u32,
            c @ '2'..='7' => c as u32 - '2' as u32 + 26,
            '=' => {
                ended = true;
                continue;
            }
            c if c.is_whitespace() || c == '-' => continue,
            _ => return None,
        };
        // Letters after the padding are no Base32.
        if ended {
            return None;
        }
        buffer = (buffer << 5) | value;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
            buffer &= (1 << bits) - 1;
        }
    }
    (!out.is_empty()).then_some(out)
}

/// The code of `secret` at `unix_seconds`, `digits` digits long.
pub fn totp(secret: &[u8], algorithm: Algorithm, digits: u32, period: u64, unix_seconds: u64) -> String {
    let counter = (unix_seconds / period).to_be_bytes();
    macro_rules! mac {
        ($hash:ty) => {{
            let mut mac = <Hmac<$hash>>::new_from_slice(secret).expect("HMAC takes keys of any length");
            mac.update(&counter);
            mac.finalize().into_bytes().to_vec()
        }};
    }
    let hash = match algorithm {
        Algorithm::Sha1 => mac!(sha1::Sha1),
        Algorithm::Sha256 => mac!(sha2::Sha256),
        Algorithm::Sha512 => mac!(sha2::Sha512),
    };
    let offset = usize::from(hash[hash.len() - 1] & 0x0f);
    let word = u32::from_be_bytes(hash[offset..offset + 4].try_into().expect("four bytes")) & 0x7fff_ffff;
    let code = u64::from(word) % 10_u64.pow(digits);
    format!("{code:0width$}", width = digits as usize)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// RFC 6238, appendix B.
    #[test]
    fn rfc_6238_vectors() {
        let seed = |len: usize| -> Vec<u8> { b"1234567890".iter().copied().cycle().take(len).collect() };
        let cases = [
            (59, "94287082", "46119246", "90693936"),
            (1111111109, "07081804", "68084774", "25091201"),
            (1111111111, "14050471", "67062674", "99943326"),
            (1234567890, "89005924", "91819424", "93441116"),
            (2000000000, "69279037", "90698825", "38618901"),
            (20000000000, "65353130", "77737706", "47863826"),
        ];
        for (time, sha1, sha256, sha512) in cases {
            assert_eq!(totp(&seed(20), Algorithm::Sha1, 8, 30, time), sha1);
            assert_eq!(totp(&seed(32), Algorithm::Sha256, 8, 30, time), sha256);
            assert_eq!(totp(&seed(64), Algorithm::Sha512, 8, 30, time), sha512);
        }
    }

    #[test]
    fn six_digits_keep_leading_zeros() {
        // The last six digits of the RFC's 07081804.
        let secret = b"12345678901234567890";
        assert_eq!(totp(secret, Algorithm::Sha1, 6, 30, 1111111109), "081804");
    }

    #[test]
    fn secrets_decode_as_typed() {
        let expected = b"Hello!\xde\xad\xbe\xef";
        for text in ["JBSWY3DPEHPK3PXP", "jbsw y3dp ehpk 3pxp", "JBSW-Y3DP-EHPK-3PXP", "JBSWY3DPEHPK3PXP===="]
        {
            assert_eq!(decode_secret(text).unwrap().as_slice(), expected);
        }
        for text in ["", "   ", "JBSW1", "JBSW0", "密钥", "MY======MY"] {
            assert!(decode_secret(text).is_none(), "{text:?}");
        }
    }
}
