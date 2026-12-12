//! TOTP (RFC 6238) and one-time recovery code primitives for mandatory MFA.

use sha2::{Digest, Sha256};
use totp_rs::{Builder, Secret};

const ISSUER: &str = "Laravel Rust Automation";

pub fn new_totp(account: &str) -> Result<(String, String), String> {
    let totp = Builder::new()
        .with_account_name(account)
        .with_issuer(Some(ISSUER))
        .build()
        .map_err(|error| error.to_string())?;
    let secret = totp.secret().to_base32();
    let uri = totp.to_url().map_err(|error| error.to_string())?;

    Ok((secret, uri))
}

pub fn totp_uri(secret: &str, account: &str) -> Result<String, String> {
    let raw = Secret::try_from_base32(secret).map_err(|error| error.to_string())?;
    let totp = Builder::new()
        .with_secret(raw)
        .with_account_name(account)
        .with_issuer(Some(ISSUER))
        .build()
        .map_err(|error| error.to_string())?;

    totp.to_url().map_err(|error| error.to_string())
}

pub fn matching_step(secret: &str, account: &str, code: &str, timestamp: u64) -> Option<u64> {
    let raw = Secret::try_from_base32(secret).ok()?;
    let totp = Builder::new()
        .with_secret(raw)
        .with_account_name(account)
        .with_issuer(Some(ISSUER))
        .build()
        .ok()?;

    totp.check(code.trim(), timestamp)
}

pub fn generate_code(secret: &str, account: &str, timestamp: u64) -> Result<String, String> {
    let raw = Secret::try_from_base32(secret).map_err(|error| error.to_string())?;
    let totp = Builder::new()
        .with_secret(raw)
        .with_account_name(account)
        .with_issuer(Some(ISSUER))
        .build()
        .map_err(|error| error.to_string())?;

    Ok(totp.generate(timestamp).to_string())
}

pub fn recovery_codes() -> Vec<String> {
    (0..8)
        .map(|_| {
            let raw = Secret::generate().to_base32();
            let short = &raw[..raw.len().min(12)];
            format!("{}-{}-{}", &short[..4], &short[4..8], &short[8..])
        })
        .collect()
}

pub fn recovery_code_hash(code: &str) -> String {
    let normalized: String = code
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric())
        .flat_map(char::to_uppercase)
        .collect();
    hex::encode(Sha256::digest(normalized.as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn totp_and_recovery_codes_verify_and_normalize() {
        let (secret, uri) = new_totp("alice@automation.local").unwrap();
        assert!(uri.starts_with("otpauth://totp/"));

        let code = generate_code(&secret, "alice@automation.local", 1_700_000_001).unwrap();
        assert_eq!(
            matching_step(&secret, "alice@automation.local", &code, 1_700_000_002),
            Some(56_666_666)
        );
        assert_eq!(
            matching_step(&secret, "alice@automation.local", "000000", 1_700_000_002),
            None
        );
        assert_eq!(
            recovery_code_hash("abcd-efgh-1234"),
            recovery_code_hash("ABCDEFGH1234")
        );
        assert_ne!(recovery_code_hash("ABCDEFGH1234"), "ABCDEFGH1234");
    }
}
