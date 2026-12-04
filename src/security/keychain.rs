//! OS keychain integration for secure secret storage.
//!
//! Provides a unified [`Keychain`] trait with platform-specific backends:
//! - Windows: Credential Manager
//! - macOS: Keychain Services
//! - Linux: Secret Service API
//! - Fallback: [`FileKeychain`] — AES-256-GCM encrypted file in the app data
//!   directory, works on all platforms. On Windows its master key is stored
//!   only as a DPAPI blob (see `docs/security/keychain-master-key-plan.md`).
//!
//! Used to store E2E encryption keys, OAuth tokens, and other sensitive
//! material so users don't need to re-enter passwords every session. The
//! native backends are backed by the `keyring` crate; see
//! `docs/security/e2e-mfa-design.md` for the design note.

use aead::{Aead, KeyInit};
use anyhow::{bail, Result};
use rand::Rng;
use std::path::PathBuf;

/// Unified keychain trait for storing and retrieving secrets.
///
/// Implementations must be thread-safe (`Send + Sync`). All operations
/// fail closed: on any error, no secret material is exposed.
pub trait Keychain: Send + Sync {
    /// Store `value` under `key_name`. If an item already exists and
    /// `overwrite` is false, returns an error.
    fn set(&self, key_name: &str, value: &[u8], overwrite: bool) -> Result<()>;
    /// Retrieve the secret value stored under `key_name`.
    fn get(&self, key_name: &str) -> Result<Vec<u8>>;
    /// Delete the secret stored under `key_name`. No error if missing.
    fn delete(&self, key_name: &str) -> Result<()>;
    /// Return `true` if an item exists under `key_name`.
    fn contains(&self, key_name: &str) -> Result<bool>;
}

/// Cross-platform file-based keychain using AES-256-GCM encryption.
///
/// Each entry is stored as a separate file in `dir`:
/// `<dir>/<key_name>.keychain` containing nonce || ciphertext.
///
/// `master_key` is used to encrypt all stored values. It should be
/// derived from a user password or generated randomly and stored
/// in the OS keychain (see [`OsKeychain`]).
pub struct FileKeychain {
    dir: PathBuf,
    master_key: [u8; 32],
}

impl FileKeychain {
    /// Create a new file keychain. `dir` is created if missing.
    pub fn new(dir: PathBuf, master_key: [u8; 32]) -> Result<Self> {
        std::fs::create_dir_all(&dir).map_err(|e| anyhow::anyhow!("create dir: {e}"))?;
        Ok(Self { dir, master_key })
    }

    fn entry_path(&self, key_name: &str) -> PathBuf {
        self.dir.join(format!("{}.keychain", key_name))
    }

    fn encrypt_value(&self, value: &[u8]) -> Result<Vec<u8>> {
        let nonce_bytes: [u8; 12] = rand::thread_rng().gen();
        let nonce: hybrid_array::Array<u8, typenum::U12> = nonce_bytes.into();
        let key_arr: hybrid_array::Array<u8, typenum::U32> = self.master_key.into();
        let cipher = aes_gcm::Aes256Gcm::new(&key_arr);
        let ciphertext = cipher
            .encrypt(&nonce, value)
            .map_err(|e| anyhow::anyhow!("encrypt: {e}"))?;
        let mut out = nonce_bytes.to_vec();
        out.extend_from_slice(&ciphertext);
        Ok(out)
    }

    fn decrypt_value(&self, encrypted: &[u8]) -> Result<Vec<u8>> {
        if encrypted.len() < 12 {
            bail!("ciphertext too short");
        }
        let (nonce_bytes, ciphertext) = encrypted.split_at(12);
        let nonce_arr = <[u8; 12]>::try_from(nonce_bytes)?;
        let nonce: hybrid_array::Array<u8, typenum::U12> = nonce_arr.into();
        let key_arr: hybrid_array::Array<u8, typenum::U32> = self.master_key.into();
        let cipher = aes_gcm::Aes256Gcm::new(&key_arr);
        cipher
            .decrypt(&nonce, ciphertext)
            .map_err(|e| anyhow::anyhow!("decrypt: {e}"))
    }
}

impl Keychain for FileKeychain {
    fn set(&self, key_name: &str, value: &[u8], overwrite: bool) -> Result<()> {
        let path = self.entry_path(key_name);
        if path.exists() && !overwrite {
            bail!("keychain item already exists: {key_name}");
        }
        let encrypted = self.encrypt_value(value)?;
        std::fs::write(&path, encrypted).map_err(|e| anyhow::anyhow!("write: {e}"))?;
        Ok(())
    }

    fn get(&self, key_name: &str) -> Result<Vec<u8>> {
        let path = self.entry_path(key_name);
        if !path.exists() {
            bail!("keychain item not found: {key_name}");
        }
        let encrypted = std::fs::read(&path).map_err(|e| anyhow::anyhow!("read: {e}"))?;
        self.decrypt_value(&encrypted)
    }

    fn delete(&self, key_name: &str) -> Result<()> {
        let path = self.entry_path(key_name);
        if path.exists() {
            std::fs::remove_file(&path).map_err(|e| anyhow::anyhow!("delete: {e}"))?;
        }
        Ok(())
    }

    fn contains(&self, key_name: &str) -> Result<bool> {
        Ok(self.entry_path(key_name).exists())
    }
}

/// Credential-store service name used for every Pinpoint entry.
#[allow(dead_code)]
const SERVICE: &str = "pinpoint";

/// OS-native keychain backend.
///
/// On Windows this wraps Credential Manager; on macOS, Keychain Services;
/// on Linux, the Secret Service API. On platforms without a native backend
/// (Android/iOS/WebAssembly) [`OsKeychain::open`] returns an error and
/// callers should fall back to [`FileKeychain`].
pub struct OsKeychain {
    #[cfg(any(target_os = "windows", target_os = "macos", target_os = "linux"))]
    service: String,
}

impl OsKeychain {
    /// Attempt to open the OS-native keychain. Returns an error when the
    /// platform store is unavailable (for example headless Linux without a
    /// Secret Service) so callers can fall back to [`FileKeychain`].
    pub fn open() -> Result<Box<dyn Keychain>> {
        #[cfg(any(target_os = "windows", target_os = "macos", target_os = "linux"))]
        {
            // `Entry::new` fails closed with `NoDefaultStore` when the
            // platform credential store could not be initialized.
            keyring::Entry::new(SERVICE, "probe")?;
            Ok(Box::new(Self {
                service: SERVICE.to_string(),
            }))
        }
        #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
        {
            bail!("OS-native keychain not available on this platform; use FileKeychain");
        }
    }
}

#[cfg(any(target_os = "windows", target_os = "macos", target_os = "linux"))]
impl Keychain for OsKeychain {
    fn set(&self, key_name: &str, value: &[u8], overwrite: bool) -> Result<()> {
        let entry = keyring::Entry::new(&self.service, key_name)
            .map_err(|e| anyhow::anyhow!("keychain open: {e}"))?;
        if !overwrite {
            match entry.get_secret() {
                Ok(_) => bail!("keychain item already exists: {key_name}"),
                Err(keyring::Error::NoEntry) => {}
                Err(e) => return Err(anyhow::anyhow!("keychain lookup: {e}")),
            }
        }
        entry
            .set_secret(value)
            .map_err(|e| anyhow::anyhow!("keychain store: {e}"))?;
        Ok(())
    }

    fn get(&self, key_name: &str) -> Result<Vec<u8>> {
        let entry = keyring::Entry::new(&self.service, key_name)
            .map_err(|e| anyhow::anyhow!("keychain open: {e}"))?;
        entry
            .get_secret()
            .map_err(|e| anyhow::anyhow!("keychain read: {e}"))
    }

    fn delete(&self, key_name: &str) -> Result<()> {
        let entry = keyring::Entry::new(&self.service, key_name)
            .map_err(|e| anyhow::anyhow!("keychain open: {e}"))?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(anyhow::anyhow!("keychain delete: {e}")),
        }
    }

    fn contains(&self, key_name: &str) -> Result<bool> {
        let entry = keyring::Entry::new(&self.service, key_name)
            .map_err(|e| anyhow::anyhow!("keychain open: {e}"))?;
        match entry.get_secret() {
            Ok(_) => Ok(true),
            Err(keyring::Error::NoEntry) => Ok(false),
            Err(e) => Err(anyhow::anyhow!("keychain lookup: {e}")),
        }
    }
}

/// Name of the master key entry stored in the keychain.
pub const MASTER_KEY_NAME: &str = "master_key";

/// Plain fallback master key file (Unix and other non-Windows platforms).
const MASTER_KEY_FILE: &str = "master.key";

/// DPAPI-protected fallback master key (Windows). It never holds the raw key.
#[cfg(windows)]
const PROTECTED_MASTER_KEY_FILE: &str = "master.key.dpapi";

/// Entropy that binds the DPAPI blob to this purpose, so a blob from another
/// DPAPI user of the same account cannot be swapped in unnoticed.
#[cfg(windows)]
const DPAPI_ENTROPY: &[u8] = b"pinpoint-fallback-master-key-v1";

/// Open the best available keychain for this platform.
///
/// Prefers the OS-native store ([`OsKeychain`]); when it is unavailable
/// (headless Linux, platforms without a native backend) and `dir` is
/// writable, falls back to [`FileKeychain`]. The fallback master key lives in
/// `dir` next to the entries it protects, so on Windows it is stored only as a
/// DPAPI blob that the same Windows user on the same machine can open. Other
/// platforms keep the plain `master.key` file with owner-only permissions on
/// Unix. Returns an error when neither is possible.
pub fn open_default(dir: Option<PathBuf>) -> Result<Box<dyn Keychain>> {
    if let Ok(kc) = OsKeychain::open() {
        return Ok(kc);
    }
    let dir = match dir {
        Some(d) => d,
        None => bail!("no OS keychain available and no writable app data dir"),
    };
    let master_key = load_or_create_master_key(&dir)?;
    Ok(Box::new(FileKeychain::new(dir, master_key)?))
}

/// Load the fallback master key from `dir`, generating and persisting a fresh
/// 256-bit key on first use (non-Windows platforms).
#[cfg(not(windows))]
fn load_or_create_master_key(dir: &std::path::Path) -> Result<[u8; 32]> {
    let path = dir.join(MASTER_KEY_FILE);
    if let Ok(bytes) = std::fs::read(&path) {
        if let Ok(key) = <[u8; 32]>::try_from(bytes.as_slice()) {
            return Ok(key);
        }
    }
    let key: [u8; 32] = rand::thread_rng().gen();
    std::fs::write(&path, key).map_err(|e| anyhow::anyhow!("write master key: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    }
    Ok(key)
}

/// Load the fallback master key from `dir` on Windows, where it is kept only
/// as a DPAPI blob.
///
/// A plain `master.key` written by an earlier build is migrated: the same key
/// bytes are wrapped, the blob is read back and checked, and only then is the
/// plain file removed. Entries stay valid because the key does not change.
/// An unreadable blob is an error, never a reason to mint a new key, since a
/// new key would silently orphan every encrypted entry.
#[cfg(windows)]
fn load_or_create_master_key(dir: &std::path::Path) -> Result<[u8; 32]> {
    std::fs::create_dir_all(dir).map_err(|e| anyhow::anyhow!("create dir: {e}"))?;
    let protected_path = dir.join(PROTECTED_MASTER_KEY_FILE);
    let legacy_path = dir.join(MASTER_KEY_FILE);

    if protected_path.exists() {
        let blob = std::fs::read(&protected_path)
            .map_err(|e| anyhow::anyhow!("read protected master key: {e}"))?;
        let key = key_from_bytes(&dpapi_unprotect(&blob)?)?;
        // A plain copy left by an interrupted migration must not outlive the blob.
        if legacy_path.exists() {
            std::fs::remove_file(&legacy_path)
                .map_err(|e| anyhow::anyhow!("remove plain master key: {e}"))?;
        }
        return Ok(key);
    }

    let key = if legacy_path.exists() {
        let bytes =
            std::fs::read(&legacy_path).map_err(|e| anyhow::anyhow!("read master key: {e}"))?;
        key_from_bytes(&bytes)?
    } else {
        rand::thread_rng().gen()
    };

    let blob = dpapi_protect(&key)?;
    write_file_atomically(&protected_path, &blob)?;
    // Read the blob back and confirm it opens to this key before the plain
    // copy is removed.
    let stored = std::fs::read(&protected_path)
        .map_err(|e| anyhow::anyhow!("read protected master key: {e}"))?;
    if dpapi_unprotect(&stored)?.as_slice() != key.as_slice() {
        bail!("protected master key does not reopen to the same key");
    }
    if legacy_path.exists() {
        std::fs::remove_file(&legacy_path)
            .map_err(|e| anyhow::anyhow!("remove plain master key: {e}"))?;
    }
    Ok(key)
}

#[cfg(windows)]
fn key_from_bytes(bytes: &[u8]) -> Result<[u8; 32]> {
    <[u8; 32]>::try_from(bytes).map_err(|_| anyhow::anyhow!("master key has the wrong length"))
}

/// Write `bytes` to a temporary file beside `path`, flush it to disk, and
/// rename it over `path`, so a crash never leaves a half-written key.
#[cfg(windows)]
fn write_file_atomically(path: &std::path::Path, bytes: &[u8]) -> Result<()> {
    use std::io::Write;
    let tmp = path.with_extension("tmp");
    {
        let mut file =
            std::fs::File::create(&tmp).map_err(|e| anyhow::anyhow!("write master key: {e}"))?;
        file.write_all(bytes)
            .map_err(|e| anyhow::anyhow!("write master key: {e}"))?;
        file.sync_all()
            .map_err(|e| anyhow::anyhow!("write master key: {e}"))?;
    }
    std::fs::rename(&tmp, path).map_err(|e| anyhow::anyhow!("write master key: {e}"))
}

/// Protect `plain` with DPAPI in user scope. Only this Windows user on this
/// machine can unprotect the result.
#[cfg(windows)]
fn dpapi_protect(plain: &[u8]) -> Result<Vec<u8>> {
    dpapi_call(plain, true)
}

/// Reverse [`dpapi_protect`]. Fails for a blob that is corrupt, tampered with,
/// or protected for another user or machine.
#[cfg(windows)]
fn dpapi_unprotect(blob: &[u8]) -> Result<Vec<u8>> {
    dpapi_call(blob, false)
}

#[cfg(windows)]
fn dpapi_call(input: &[u8], protect: bool) -> Result<Vec<u8>> {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    let input_len =
        u32::try_from(input.len()).map_err(|_| anyhow::anyhow!("DPAPI input too large"))?;
    let input_blob = CRYPT_INTEGER_BLOB {
        cbData: input_len,
        pbData: input.as_ptr().cast_mut(),
    };
    let entropy = CRYPT_INTEGER_BLOB {
        cbData: DPAPI_ENTROPY.len() as u32,
        pbData: DPAPI_ENTROPY.as_ptr().cast_mut(),
    };
    let mut output = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };
    // SAFETY: every pointer refers to a slice or struct that outlives the call.
    // DPAPI allocates `output.pbData` on success; it is copied out and released
    // with LocalFree below. UI is forbidden, so the call never blocks on a prompt.
    let ok = unsafe {
        if protect {
            CryptProtectData(
                &input_blob,
                std::ptr::null(),
                &entropy,
                std::ptr::null(),
                std::ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        } else {
            CryptUnprotectData(
                &input_blob,
                std::ptr::null_mut(),
                &entropy,
                std::ptr::null(),
                std::ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        }
    };
    if ok == 0 {
        let error = std::io::Error::last_os_error();
        bail!(
            "DPAPI {} failed: {error}",
            if protect { "protect" } else { "unprotect" }
        );
    }
    if output.pbData.is_null() {
        bail!("DPAPI returned no data");
    }
    // SAFETY: on success DPAPI returns `cbData` readable bytes at `pbData`.
    let result =
        unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec() };
    // SAFETY: `pbData` was allocated by DPAPI with LocalAlloc, so LocalFree is its
    // matching release, and it is not used after this call.
    unsafe {
        LocalFree(output.pbData.cast());
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The OS credential store is shared by the whole process. The tests that
    /// write to it run one at a time, because parallel writes can race: a
    /// credential that was just set could then read back as missing on Windows.
    static OS_STORE: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn file_keychain_round_trip() {
        let dir = std::env::temp_dir().join(format!("pinpoint-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let master_key = [42u8; 32];
        let kc = FileKeychain::new(dir.clone(), master_key).unwrap();

        // Not found initially.
        assert!(kc.get("nonexistent").is_err());

        // Set and get.
        kc.set("location_key", b"secret-value-123", false).unwrap();
        assert!(kc.contains("location_key").unwrap());
        let val = kc.get("location_key").unwrap();
        assert_eq!(val, b"secret-value-123");

        // Overwrite without flag fails.
        assert!(kc.set("location_key", b"new-value", false).is_err());
        // Overwrite with flag succeeds.
        kc.set("location_key", b"new-value", true).unwrap();
        let val = kc.get("location_key").unwrap();
        assert_eq!(val, b"new-value");

        // Delete.
        kc.delete("location_key").unwrap();
        assert!(!kc.contains("location_key").unwrap());
        assert!(kc.get("location_key").is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn file_keychain_encrypts_at_rest() {
        let dir = std::env::temp_dir().join(format!("pinpoint-test-enc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let master_key = [99u8; 32];
        let kc = FileKeychain::new(dir.clone(), master_key).unwrap();

        kc.set("sensitive", b"top-secret-plaintext", false).unwrap();

        // Raw file should not contain plaintext.
        let path = kc.entry_path("sensitive");
        let raw = std::fs::read(&path).unwrap();
        let needle = b"top-secret-plaintext";
        assert!(!raw.windows(needle.len()).any(|w| w == needle));

        // But decryption recovers it.
        let val = kc.get("sensitive").unwrap();
        assert_eq!(val, b"top-secret-plaintext");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn os_keychain_round_trip() {
        let _serial = OS_STORE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        // Only runs on platforms with a native store (Windows/macOS/Linux).
        let kc = match OsKeychain::open() {
            Ok(kc) => kc,
            Err(_) => return,
        };
        let name = format!("pinpoint-test-{}", std::process::id());
        let _ = kc.delete(&name);
        // Headless/sessionless Windows can return ERROR_NO_SUCH_LOGON_SESSION
        // even though `open()` succeeded; skip rather than fail the suite.
        if kc.set(&name, b"os-secret-value", false).is_err() {
            eprintln!("skipping OS keychain round trip: platform storage unavailable");
            return;
        }
        assert!(kc.contains(&name).unwrap());
        let val = kc.get(&name).unwrap();
        assert_eq!(val, b"os-secret-value");
        // Overwrite without flag fails.
        assert!(kc.set(&name, b"new", false).is_err());
        // Overwrite with flag succeeds.
        kc.set(&name, b"new", true).unwrap();
        assert_eq!(kc.get(&name).unwrap(), b"new");
        kc.delete(&name).unwrap();
        assert!(!kc.contains(&name).unwrap());
        assert!(kc.get(&name).is_err());
    }

    #[test]
    fn open_default_returns_a_usable_keychain() {
        let _serial = OS_STORE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let dir = std::env::temp_dir().join(format!("pinpoint-default-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let name = format!("default-{}", std::process::id());
        let kc = match open_default(Some(dir.clone())) {
            Ok(kc) => kc,
            Err(_) => return,
        };
        let _ = kc.delete(&name);
        if kc.set(&name, b"v", false).is_err() {
            eprintln!("skipping default keychain test: platform storage unavailable");
            let _ = std::fs::remove_dir_all(&dir);
            return;
        }
        assert_eq!(kc.get(&name).unwrap(), b"v");
        kc.delete(&name).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(windows)]
    fn fresh_dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("pinpoint-{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[cfg(windows)]
    #[test]
    fn dpapi_round_trip_hides_the_plain_text() {
        let plain = b"0123456789abcdef0123456789abcdef";
        let blob = dpapi_protect(plain).unwrap();
        assert!(!blob.windows(plain.len()).any(|w| w == plain));
        assert_eq!(dpapi_unprotect(&blob).unwrap(), plain);
        // A tampered blob is refused, not decrypted to something else.
        let mut tampered = blob.clone();
        let last = tampered.len() - 1;
        tampered[last] ^= 0x01;
        assert!(dpapi_unprotect(&tampered).is_err());
    }

    #[cfg(windows)]
    #[test]
    fn windows_master_key_is_stored_only_as_a_dpapi_blob() {
        let dir = fresh_dir("dpapi-blob");
        let key = load_or_create_master_key(&dir).unwrap();
        assert!(dir.join(PROTECTED_MASTER_KEY_FILE).exists());
        assert!(!dir.join(MASTER_KEY_FILE).exists());
        // The raw key appears in no file of the app-data folder.
        for entry in std::fs::read_dir(&dir).unwrap() {
            let raw = std::fs::read(entry.unwrap().path()).unwrap();
            assert!(
                !raw.windows(key.len()).any(|w| w == key.as_slice()),
                "raw master key on disk"
            );
        }
        // The next start opens the same key.
        assert_eq!(load_or_create_master_key(&dir).unwrap(), key);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(windows)]
    #[test]
    fn plain_master_key_from_an_earlier_build_is_migrated() {
        let dir = fresh_dir("dpapi-migrate");
        std::fs::create_dir_all(&dir).unwrap();
        let legacy = [17u8; 32];
        std::fs::write(dir.join(MASTER_KEY_FILE), legacy).unwrap();

        // Same key bytes after migration, so existing entries still open.
        let kc = FileKeychain::new(dir.clone(), load_or_create_master_key(&dir).unwrap()).unwrap();
        assert!(
            !dir.join(MASTER_KEY_FILE).exists(),
            "plain key must be removed"
        );
        assert!(dir.join(PROTECTED_MASTER_KEY_FILE).exists());
        kc.set("location_key", b"kept", false).unwrap();

        let again =
            FileKeychain::new(dir.clone(), load_or_create_master_key(&dir).unwrap()).unwrap();
        assert_eq!(again.get("location_key").unwrap(), b"kept");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(windows)]
    #[test]
    fn unreadable_protected_key_is_an_error_not_a_new_key() {
        let dir = fresh_dir("dpapi-corrupt");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(PROTECTED_MASTER_KEY_FILE), b"not a dpapi blob").unwrap();

        assert!(load_or_create_master_key(&dir).is_err());
        // The unreadable blob is left in place, so nothing is silently replaced.
        assert_eq!(
            std::fs::read(dir.join(PROTECTED_MASTER_KEY_FILE)).unwrap(),
            b"not a dpapi blob"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
