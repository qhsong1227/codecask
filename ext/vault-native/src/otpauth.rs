//! What a scanned QR code says: `otpauth://totp/...` key URIs, and the codes
//! people scan by mistake, told apart so the app can say what to do.

use zeroize::Zeroizing;

use crate::otp::{Algorithm, decode_secret};

/// A new account, before it is stored.
pub struct NewAccount {
    pub issuer: String,
    pub name: String,
    pub secret: Zeroizing<Vec<u8>>,
    pub algorithm: Algorithm,
    pub digits: u32,
    pub period: u64,
}

/// Why a scanned text adds no account.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScanError {
    /// No QR code of an authenticator.
    NotOtp,
    /// A push sign-in code, which only the service's own app can use.
    VendorPush,
    /// Another app's export of several accounts.
    BulkExport,
    /// A counter-based account (`otpauth://hotp`).
    CounterBased,
    /// An authenticator's code with a missing or impossible value.
    Malformed,
}

/// Longest issuer or account name kept, in characters.
const MAX_LABEL: usize = 128;

fn percent_decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = bytes.get(i + 1..i + 3)?;
            let digit = |b: u8| (b as char).to_digit(16);
            out.push((digit(hex[0])? * 16 + digit(hex[1])?) as u8);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// A label as it is shown: trimmed, without control characters, not endless.
pub fn clean_label(text: &str) -> String {
    let kept: String = text.chars().filter(|c| !c.is_control()).collect();
    kept.trim().chars().take(MAX_LABEL).collect()
}

/// Parses the text of a QR code.
pub fn parse(text: &str) -> Result<NewAccount, ScanError> {
    let text = text.trim();
    let (scheme, rest) = text.split_once("://").ok_or(ScanError::NotOtp)?;
    match scheme.to_ascii_lowercase().as_str() {
        "otpauth" => {}
        "phonefactor" | "msauth" => return Err(ScanError::VendorPush),
        "otpauth-migration" => return Err(ScanError::BulkExport),
        _ => return Err(ScanError::NotOtp),
    }
    let rest = rest.split('#').next().unwrap_or_default();
    let (path, query) = rest.split_once('?').ok_or(ScanError::Malformed)?;
    let (kind, label) = path.split_once('/').unwrap_or((path, ""));
    match kind.to_ascii_lowercase().as_str() {
        "totp" => {}
        "hotp" => return Err(ScanError::CounterBased),
        _ => return Err(ScanError::Malformed),
    }

    let (mut secret, mut issuer) = (None, None);
    let (mut algorithm, mut digits, mut period) = (Algorithm::Sha1, 6, 30);
    for pair in query.split('&') {
        let (key, raw) = pair.split_once('=').unwrap_or((pair, ""));
        match key.to_ascii_lowercase().as_str() {
            "secret" => {
                let text = Zeroizing::new(percent_decode(raw).ok_or(ScanError::Malformed)?);
                secret = Some(decode_secret(&text).ok_or(ScanError::Malformed)?);
            }
            // `+` is a space here: services build the query as a form.
            "issuer" => issuer = percent_decode(&raw.replace('+', " ")),
            "algorithm" => {
                algorithm = match raw.to_ascii_uppercase().replace('-', "").as_str() {
                    "SHA1" | "HMACSHA1" | "" => Algorithm::Sha1,
                    "SHA256" | "HMACSHA256" => Algorithm::Sha256,
                    "SHA512" | "HMACSHA512" => Algorithm::Sha512,
                    _ => return Err(ScanError::Malformed),
                }
            }
            "digits" => {
                digits = raw.parse().ok().filter(|d| (6..=8).contains(d)).ok_or(ScanError::Malformed)?;
            }
            "period" => {
                period = raw.parse().ok().filter(|p| (5..=300).contains(p)).ok_or(ScanError::Malformed)?;
            }
            _ => {}
        }
    }

    let label = percent_decode(label).ok_or(ScanError::Malformed)?;
    let (label_issuer, name) = match label.split_once(':') {
        Some((issuer, name)) => (Some(issuer), name),
        None => (None, label.as_str()),
    };
    let issuer = issuer
        .as_deref()
        .map(clean_label)
        .filter(|issuer| !issuer.is_empty())
        .or_else(|| label_issuer.map(clean_label))
        .unwrap_or_default();
    Ok(NewAccount {
        issuer,
        name: clean_label(name),
        secret: secret.ok_or(ScanError::Malformed)?,
        algorithm,
        digits,
        period,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn error(text: &str) -> ScanError {
        parse(text).err().unwrap_or_else(|| panic!("{text} parsed"))
    }

    #[test]
    fn a_work_account() {
        let account =
            parse("otpauth://totp/Example%3Adana%40example.com?secret=jbswy3dpehpk3pxp&issuer=Example")
                .unwrap();
        assert_eq!(account.issuer, "Example");
        assert_eq!(account.name, "dana@example.com");
        assert_eq!((account.algorithm, account.digits, account.period), (Algorithm::Sha1, 6, 30));
        assert_eq!(account.secret.as_slice(), b"Hello!\xde\xad\xbe\xef");
    }

    #[test]
    fn every_parameter() {
        let account = parse(
            "OTPAUTH://TOTP/dana?secret=JBSWY3DPEHPK3PXP&issuer=Example+Corp&algorithm=SHA256&digits=8&period=60",
        )
        .unwrap();
        assert_eq!(account.issuer, "Example Corp");
        assert_eq!(account.name, "dana");
        assert_eq!((account.algorithm, account.digits, account.period), (Algorithm::Sha256, 8, 60));
    }

    #[test]
    fn the_issuer_falls_back_to_the_label() {
        let account = parse("otpauth://totp/GitHub:%20dana?secret=JBSWY3DPEHPK3PXP").unwrap();
        assert_eq!((account.issuer.as_str(), account.name.as_str()), ("GitHub", "dana"));
        let account =
            parse("otpauth://totp/%E5%85%AC%E5%8F%B8:dana?secret=JBSWY3DPEHPK3PXP&issuer=").unwrap();
        assert_eq!(account.issuer, "公司");
    }

    #[test]
    fn other_codes_are_told_apart() {
        assert_eq!(error("https://example.com"), ScanError::NotOtp);
        assert_eq!(error("hello"), ScanError::NotOtp);
        assert_eq!(
            error("phonefactor://activate_account?code=1&url=https%3A%2F%2Fexample.com"),
            ScanError::VendorPush
        );
        assert_eq!(error("otpauth-migration://offline?data=abc"), ScanError::BulkExport);
        assert_eq!(error("otpauth://hotp/dana?secret=JBSWY3DPEHPK3PXP&counter=1"), ScanError::CounterBased);
    }

    #[test]
    fn impossible_values_are_refused() {
        for query in [
            "issuer=x",
            "secret=",
            "secret=not!base32",
            "secret=JBSWY3DPEHPK3PXP&digits=5",
            "secret=JBSWY3DPEHPK3PXP&digits=99",
            "secret=JBSWY3DPEHPK3PXP&period=0",
            "secret=JBSWY3DPEHPK3PXP&algorithm=MD5",
        ] {
            assert_eq!(error(&format!("otpauth://totp/dana?{query}")), ScanError::Malformed, "{query}");
        }
        assert_eq!(error("otpauth://totp/dana"), ScanError::Malformed);
        assert_eq!(error("otpauth://totp/%zz?secret=JBSWY3DPEHPK3PXP"), ScanError::Malformed);
    }
}
