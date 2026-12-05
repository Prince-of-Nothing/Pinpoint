//! Security — Ed25519 signature for the offline pack catalog (issue #706).
//!
//! The catalog lists the packs the installer will fetch and the hashes it will
//! accept. Those hashes come from the same host as the packs, so a compromised
//! host could swap both. A release signature over the exact catalog bytes,
//! checked against a public key pinned in the app, closes that gap.
//!
//! The signature is a detached file served beside the catalog as
//! `catalog.json.sig`. It holds the 64 signature bytes as standard base64.
//! [`crate::region_catalog`] fetches it and calls [`verify_catalog`] before any
//! remote catalog is parsed or used. The private key stays with the owner;
//! the signing and pinning steps are in `docs/offline/catalog-security.md`.

use base64::engine::{general_purpose::STANDARD as BASE64_STANDARD, Engine as _};
use ed25519_dalek::{Signature, VerifyingKey};

/// Ed25519 public key that verifies the remote offline catalog.
///
/// Pinned from the owner's key ceremony (`docs/offline/catalog-security.md`,
/// section 8). The private key stays in the owner's `pinpoint-signing` folder
/// and is never in the repository. A catalog signed by any other key is refused.
pub const PINNED_CATALOG_KEY: Option<[u8; 32]> = Some([
    0xf1, 0x70, 0xa7, 0xe7, 0xcf, 0xbf, 0x8a, 0x0b, 0x24, 0x70, 0xd9, 0xc1, 0xa4, 0xd3, 0x70, 0xb9,
    0xf4, 0x9f, 0x0a, 0x0c, 0x48, 0x2a, 0x92, 0xef, 0xbf, 0x42, 0x4c, 0xa5, 0x3b, 0xd7, 0xf6, 0xcd,
]);

/// Why a catalog signature was refused.
#[derive(Debug, PartialEq, Eq)]
pub enum CatalogSignatureError {
    /// The pinned public key is not a valid Ed25519 point.
    InvalidKey,
    /// The signature bytes are not a well-formed Ed25519 signature.
    MalformedSignature,
    /// The signature is well formed but does not match the catalog and key.
    Mismatch,
}

/// Parse a detached signature file: standard base64 of the 64 signature bytes,
/// with surrounding whitespace allowed.
pub fn parse_signature_text(text: &[u8]) -> Result<[u8; 64], CatalogSignatureError> {
    let text = std::str::from_utf8(text).map_err(|_| CatalogSignatureError::MalformedSignature)?;
    let bytes = BASE64_STANDARD
        .decode(text.trim())
        .map_err(|_| CatalogSignatureError::MalformedSignature)?;
    <[u8; 64]>::try_from(bytes.as_slice()).map_err(|_| CatalogSignatureError::MalformedSignature)
}

/// Verify `signature` over the exact `catalog` bytes with the pinned `public_key`.
///
/// Uses strict verification, which also rejects small-order keys.
pub fn verify_catalog(
    catalog: &[u8],
    signature: &[u8],
    public_key: &[u8; 32],
) -> Result<(), CatalogSignatureError> {
    let key =
        VerifyingKey::from_bytes(public_key).map_err(|_| CatalogSignatureError::InvalidKey)?;
    let signature =
        Signature::from_slice(signature).map_err(|_| CatalogSignatureError::MalformedSignature)?;
    key.verify_strict(catalog, &signature)
        .map_err(|_| CatalogSignatureError::Mismatch)
}

#[cfg(test)]
mod tests {
    use super::{parse_signature_text, verify_catalog, CatalogSignatureError, PINNED_CATALOG_KEY};
    use base64::engine::{general_purpose::STANDARD, Engine as _};
    use ed25519_dalek::{Signer, SigningKey, VerifyingKey};

    /// The owner's pinned key must be a real Ed25519 point. A mistyped byte in
    /// the pasted key would otherwise show up only as a refused catalog.
    #[test]
    fn the_pinned_catalog_key_is_a_valid_ed25519_point() {
        let key = PINNED_CATALOG_KEY.expect("the owner's catalog signing key is pinned");
        assert!(VerifyingKey::from_bytes(&key).is_ok());
    }

    /// A fresh key per test, so no key material is written into the source.
    fn fresh_key() -> SigningKey {
        SigningKey::generate(&mut rand::rngs::OsRng)
    }

    #[test]
    fn a_signed_catalog_verifies() {
        let key = fresh_key();
        let catalog = br#"{"regions":[{"id":"moldova","version":"1"}]}"#;
        let signature = key.sign(catalog).to_bytes();
        let public = key.verifying_key().to_bytes();
        assert_eq!(verify_catalog(catalog, &signature, &public), Ok(()));
    }

    #[test]
    fn a_changed_catalog_is_refused() {
        let key = fresh_key();
        let signature = key.sign(b"original catalog").to_bytes();
        let public = key.verifying_key().to_bytes();
        assert_eq!(
            verify_catalog(b"tampered catalog", &signature, &public),
            Err(CatalogSignatureError::Mismatch)
        );
    }

    #[test]
    fn a_catalog_signed_by_another_key_is_refused() {
        let signer = fresh_key();
        let pinned = fresh_key();
        let catalog = b"catalog";
        let signature = signer.sign(catalog).to_bytes();
        let public = pinned.verifying_key().to_bytes();
        assert_eq!(
            verify_catalog(catalog, &signature, &public),
            Err(CatalogSignatureError::Mismatch)
        );
    }

    #[test]
    fn a_short_signature_is_malformed() {
        let key = fresh_key();
        let public = key.verifying_key().to_bytes();
        assert_eq!(
            verify_catalog(b"catalog", &[0u8; 10], &public),
            Err(CatalogSignatureError::MalformedSignature)
        );
    }

    #[test]
    fn a_signature_file_round_trips_through_base64() {
        let key = fresh_key();
        let catalog = b"catalog";
        let text = format!("  {}\n", STANDARD.encode(key.sign(catalog).to_bytes()));
        let signature = parse_signature_text(text.as_bytes()).expect("well-formed file");
        let public = key.verifying_key().to_bytes();
        assert_eq!(verify_catalog(catalog, &signature, &public), Ok(()));
    }

    #[test]
    fn a_signature_file_with_the_wrong_length_or_alphabet_is_malformed() {
        assert_eq!(
            parse_signature_text(b"not base64 !!"),
            Err(CatalogSignatureError::MalformedSignature)
        );
        let short = STANDARD.encode([1u8; 63]);
        assert_eq!(
            parse_signature_text(short.as_bytes()),
            Err(CatalogSignatureError::MalformedSignature)
        );
        assert_eq!(
            parse_signature_text(&[0xff, 0xfe]),
            Err(CatalogSignatureError::MalformedSignature)
        );
    }

    /// Known-answer vector from the signing steps in
    /// `docs/offline/catalog-security.md` (`openssl pkeyutl -sign -rawin`). The
    /// public key and signature are public; the signing key was discarded after
    /// the check. This pins the release tooling to the verifier.
    #[test]
    fn an_openssl_signature_from_the_documented_steps_verifies() {
        let catalog = br#"{"schema":1,"updated":"2026-12-04T00:00:00Z","regions":[]}"#;
        let public: [u8; 32] = [
            0xcd, 0x82, 0x52, 0x71, 0xbd, 0x33, 0x31, 0x79, 0xe5, 0x1c, 0x6a, 0x18, 0x31, 0x17,
            0x5b, 0x70, 0x64, 0xb1, 0x6c, 0x6f, 0x51, 0x2f, 0xda, 0xce, 0xc4, 0x55, 0x8c, 0x85,
            0x1d, 0xf2, 0xfc, 0xe2,
        ];
        let signature = parse_signature_text(
            b"dTgFeCSwyZn+mzeftv7uqyMfyUB+jjQs191ydYl3veykd+9IU26O5XCns+P21CHmfHISIsXyZIu2OaXJ71bBCg==\n",
        )
        .expect("well-formed file");
        assert_eq!(verify_catalog(catalog, &signature, &public), Ok(()));
        // One byte of change breaks it.
        let mut edited = catalog.to_vec();
        edited[1] = b'X';
        assert_eq!(
            verify_catalog(&edited, &signature, &public),
            Err(CatalogSignatureError::Mismatch)
        );
    }
}
