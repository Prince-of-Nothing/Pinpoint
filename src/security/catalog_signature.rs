//! Security — Ed25519 check for the offline pack catalog (issue #706).
//!
//! The catalog lists the packs the installer will fetch and the hashes it will
//! accept. Those hashes come from the same host as the packs, so a compromised
//! host could swap both. A release signature over the whole catalog, checked
//! against a public key pinned in the app, closes that gap.
//!
//! This module is the check only. The signing step belongs to the release
//! tooling and the key is the owner's to create. The installer does not call
//! this yet, because enforcing it before a key is pinned would block every
//! install.

use ed25519_dalek::{Signature, Verifier, VerifyingKey};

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

/// Verify `signature` over the exact `catalog` bytes with the pinned `public_key`.
pub fn verify_catalog(
    catalog: &[u8],
    signature: &[u8],
    public_key: &[u8; 32],
) -> Result<(), CatalogSignatureError> {
    let key =
        VerifyingKey::from_bytes(public_key).map_err(|_| CatalogSignatureError::InvalidKey)?;
    let signature =
        Signature::from_slice(signature).map_err(|_| CatalogSignatureError::MalformedSignature)?;
    key.verify(catalog, &signature)
        .map_err(|_| CatalogSignatureError::Mismatch)
}

#[cfg(test)]
mod tests {
    use super::{verify_catalog, CatalogSignatureError};
    use ed25519_dalek::{Signer, SigningKey};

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
}
