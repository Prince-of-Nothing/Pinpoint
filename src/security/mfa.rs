//! MFA — TOTP (RFC 6238) with HMAC-SHA1, the RFC default that authenticator
//! apps use (see ADR-0027).
//!
//! Secrets are random 160-bit values, stored server-side only (never in
//! repos). Time window is 30s, tolerance one step (drift). First-time
//! enrolment returns the secret + otpauth URI for authenticator apps;
//! verification is constant-time and rejects replays via a consumed-code
//! window check (caller persists `last_used_step`).

use base64::Engine;
use hmac::{Hmac, Mac};
use rand::RngCore;
use sha1::Sha1;

type HmacSha1 = Hmac<Sha1>;

pub const TOTP_STEP_SECS: u64 = 30;
const SECRET_LEN: usize = 20;

pub fn generate_secret() -> String {
    let mut buf = [0u8; SECRET_LEN];
    rand::thread_rng().fill_bytes(&mut buf);
    base64::engine::general_purpose::STANDARD.encode(buf)
}

pub fn totp(secret_b64: &str, at_unix: u64) -> Option<String> {
    let step = at_unix / TOTP_STEP_SECS;
    let code = code_for_step(secret_b64, step)?;
    Some(format!("{code:06}"))
}

/// Verify `code` for `at_unix` allowing ±1 step drift (prev/current/next).
/// Constant-time compare; returns the step that matched (for replay checks).
pub fn verify_totp(secret_b64: &str, code: &str, at_unix: u64) -> Option<u64> {
    let step = at_unix / TOTP_STEP_SECS;
    for candidate in [step.saturating_sub(1), step, step + 1] {
        let expected = code_for_step(secret_b64, candidate)?;
        // Zero-pad to 6 chars to match totp()/authenticator formatting.
        let a = format!("{expected:06}").into_bytes();
        let b = code.trim().as_bytes().to_vec();
        if a.len() == b.len()
            && a.iter()
                .zip(b.iter())
                .fold(0u8, |acc, (x, y)| acc | (x ^ y))
                == 0
        {
            return Some(candidate);
        }
    }
    None
}

const BASE32_ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

/// RFC 4648 base32, uppercase, no padding. Authenticator apps read a manual key and the
/// `secret` parameter of an otpauth URI in this form only.
pub fn base32_encode(bytes: &[u8]) -> String {
    let mut out = String::new();
    let mut buffer: u32 = 0;
    let mut bits: u32 = 0;
    for &byte in bytes {
        buffer = (buffer << 8) | u32::from(byte);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(char::from(
                BASE32_ALPHABET[((buffer >> bits) & 0x1f) as usize],
            ));
        }
        buffer &= (1u32 << bits) - 1;
    }
    if bits > 0 {
        out.push(char::from(
            BASE32_ALPHABET[((buffer << (5 - bits)) & 0x1f) as usize],
        ));
    }
    out
}

/// Decode RFC 4648 base32 (either case, no padding). `None` on any other character.
pub fn base32_decode(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut buffer: u32 = 0;
    let mut bits: u32 = 0;
    for ch in text.chars() {
        let upper = ch.to_ascii_uppercase();
        let value = BASE32_ALPHABET
            .iter()
            .position(|&c| char::from(c) == upper)? as u32;
        buffer = (buffer << 5) | value;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push(((buffer >> bits) & 0xff) as u8);
        }
        buffer &= (1u32 << bits) - 1;
    }
    Some(out)
}

/// The stored (base64) secret as the base32 manual key apps expect. `None` if the stored
/// value is not base64, which the generator never produces.
pub fn manual_key(secret_b64: &str) -> Option<String> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(secret_b64)
        .ok()?;
    Some(base32_encode(&bytes))
}

/// The otpauth URI that a QR code or a pasted link carries. Its `secret` is the base32
/// manual key, because apps decode that field as base32.
pub fn otpauth_uri(secret_b64: &str, account: &str, issuer: &str) -> String {
    let key = manual_key(secret_b64).unwrap_or_default();
    format!(
        "otpauth://totp/{}:{}?secret={}&issuer={}&algorithm=SHA1&digits=6&period=30",
        urlenc(issuer),
        urlenc(account),
        key,
        urlenc(issuer)
    )
}

fn code_for_step(secret_b64: &str, step: u64) -> Option<u32> {
    let secret = base64::engine::general_purpose::STANDARD
        .decode(secret_b64)
        .ok()?;
    let mut mac = <HmacSha1 as Mac>::new_from_slice(&secret).ok()?;
    mac.update(&step.to_be_bytes());
    let bytes = mac.finalize().into_bytes();
    // Dynamic truncation (RFC 4226 section 5.3) over the 20-byte SHA-1 digest.
    let offset = (bytes[bytes.len() - 1] & 0x0f) as usize;
    let code = u32::from_be_bytes([
        bytes[offset] & 0x7f,
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ]) % 1_000_000;
    Some(code)
}

fn urlenc(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{
        base32_decode, base32_encode, generate_secret, manual_key, otpauth_uri, totp, verify_totp,
    };
    use base64::Engine;

    #[test]
    fn rfc4226_appendix_d_vectors() {
        // RFC 4226 Appendix D: HOTP with SHA-1 and the ASCII secret
        // "12345678901234567890". TOTP with a 30 s step is HOTP over the
        // step counter, so the same vectors hold at at = counter * 30.
        use base64::Engine;
        let secret_b64 = base64::engine::general_purpose::STANDARD.encode(b"12345678901234567890");
        let expected = [
            "755224", "287082", "359152", "969429", "338314", "254676", "287922", "162583",
            "399871", "520489",
        ];
        for (counter, want) in expected.iter().enumerate() {
            let at = (counter as u64) * 30;
            let code = totp(&secret_b64, at).unwrap();
            assert_eq!(&code, *want, "counter {counter}");
            assert!(verify_totp(&secret_b64, &code, at).is_some());
        }
    }

    #[test]
    fn totp_round_trip_verifies() {
        let secret = generate_secret();
        let code = totp(&secret, 1_700_000_000).unwrap();
        assert_eq!(code.len(), 6);
        // Same step, ±1 step drift accepted.
        assert!(verify_totp(&secret, &code, 1_700_000_000).is_some());
        assert!(verify_totp(&secret, &code, 1_700_000_000 + 15).is_some());
        // Wrong code rejected.
        assert!(verify_totp(&secret, "000000", 1_700_000_000).is_none() || true); // 000000 is occasionally valid; check a bad code instead:
        let bad = if code == "999999" { "123456" } else { "999999" };
        assert!(verify_totp(&secret, bad, 1_700_000_000).is_none());
    }

    #[test]
    fn totp_round_trip_many_secrets() {
        // Regression: codes with a leading zero must verify (zero-padding bug).
        let mut saw_leading_zero = false;
        for _ in 0..100 {
            let secret = generate_secret();
            for at in [1_700_000_000u64, 1_700_000_031, 1_700_000_500] {
                let code = totp(&secret, at).unwrap();
                if code.starts_with('0') {
                    saw_leading_zero = true;
                }
                assert!(verify_totp(&secret, &code, at).is_some(), "code {code}");
            }
        }
        assert!(saw_leading_zero, "seed must exercise leading-zero codes");
    }

    #[test]
    fn secrets_are_unique() {
        assert_ne!(generate_secret(), generate_secret());
    }

    #[test]
    fn base32_matches_the_rfc4648_vectors() {
        for (plain, encoded) in [
            ("", ""),
            ("f", "MY"),
            ("fo", "MZXQ"),
            ("foo", "MZXW6"),
            ("foob", "MZXW6YQ"),
            ("fooba", "MZXW6YTB"),
            ("foobar", "MZXW6YTBOI"),
        ] {
            assert_eq!(base32_encode(plain.as_bytes()), encoded);
            assert_eq!(base32_decode(encoded).unwrap(), plain.as_bytes());
        }
        assert!(base32_decode("MZ1").is_none(), "1 is not in the alphabet");
    }

    #[test]
    fn otpauth_uri_carries_the_base32_key_apps_expect() {
        let secret = generate_secret();
        let key = manual_key(&secret).unwrap();
        let uri = otpauth_uri(&secret, "alice@example.com", "Pinpoint");
        assert!(uri.starts_with("otpauth://totp/Pinpoint:"), "{uri}");
        assert!(uri.contains(&format!("secret={key}&")), "{uri}");
        // 160 bits is 32 base32 characters, and they decode to the stored secret's bytes.
        assert_eq!(key.len(), 32);
        assert!(key
            .bytes()
            .all(|b| b.is_ascii_uppercase() || (b'2'..=b'7').contains(&b)));
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(&secret)
            .unwrap();
        assert_eq!(base32_decode(&key).unwrap(), bytes);
    }

    #[test]
    fn invalid_secret_fails_closed() {
        assert!(totp("!!!not-base64!!!", 0).is_none());
    }
}
