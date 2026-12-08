//! OS keychain integration for secure secret storage.
//!
//! Provides a unified [`Keychain`] trait with platform-specific backends:
//! - Windows: Credential Manager
//! - macOS: Keychain Services
//! - Linux: Secret Service API
//! - Fallback: [`FileKeychain`] — AES-256-GCM encrypted file in the app data
//!   directory, used where no native store exists. Windows refuses it, so no
//!   secret is written to disk there (see [`open_fallback`]).
//!
//! Used to store E2E encryption keys, OAuth tokens, and other sensitive
//! material so users don't need to re-enter passwords every session. The
//! native backends are backed by the `keyring` crate; see
//! `docs/security/e2e-mfa-design.md` for the design note.

use aead::{Aead, KeyInit};
use anyhow::{bail, Result};
use rand::Rng;
use std::path::{Path, PathBuf};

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

/// Open the best available keychain for this platform.
///
/// Prefers the OS-native store ([`OsKeychain`]). When it is unavailable, see
/// [`open_fallback`].
pub fn open_default(dir: Option<PathBuf>) -> Result<Box<dyn Keychain>> {
    if let Ok(kc) = OsKeychain::open() {
        return Ok(kc);
    }
    open_fallback(dir)
}

/// Returned by [`open_default`] on Linux when no Secret Service is running. The
/// launch prompt asks for a passphrase and opens the keychain with
/// [`open_with_passphrase`]. Nothing secret is stored unprotected meanwhile.
#[derive(Debug, PartialEq, Eq)]
pub struct PassphraseRequired;

impl std::fmt::Display for PassphraseRequired {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("a passphrase is needed to open the keychain")
    }
}

impl std::error::Error for PassphraseRequired {}

/// The passphrase does not open this keychain.
#[derive(Debug, PartialEq, Eq)]
pub struct WrongPassphrase;

impl std::fmt::Display for WrongPassphrase {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the passphrase does not open this keychain")
    }
}

impl std::error::Error for WrongPassphrase {}

/// Shortest passphrase the keychain accepts.
pub const MIN_PASSPHRASE_CHARS: usize = 8;

/// Random salt for the passphrase key, kept beside the entries it protects.
const PASSPHRASE_SALT_FILE: &str = "keychain.salt";
/// Entry that proves the passphrase is right: it holds a known value.
const PASSPHRASE_CHECK_NAME: &str = "passphrase_check";
const PASSPHRASE_CHECK_VALUE: &[u8] = b"pinpoint-keychain-passphrase-check-v1";

/// The file-based fallback used when no OS-native store is available.
///
/// - Windows refuses it. The owner chose this stricter policy on 2026-12-04, so
///   no secret is written to the app-data folder and the app keeps its key in
///   memory only.
/// - macOS refuses it too, as the keychain plan says: no secret on disk without
///   the native store.
/// - Linux answers [`PassphraseRequired`]. The launch prompt then asks for the
///   passphrase and opens [`open_with_passphrase`].
/// - Android wraps the master key with an AES key in Android Keystore. Only the
///   wrapped form is written, see [`load_or_create_wrapped_master_key`].
/// - Other platforms keep [`FileKeychain`] with a `master.key` in `dir`
///   (owner-only on Unix).
fn open_fallback(dir: Option<PathBuf>) -> Result<Box<dyn Keychain>> {
    if cfg!(windows) {
        bail!("Windows Credential Manager is unavailable; no secret is stored on disk");
    }
    if cfg!(target_os = "macos") {
        bail!("the macOS Keychain is unavailable; no secret is stored on disk");
    }
    let dir = match dir {
        Some(d) => d,
        None => bail!("no OS keychain available and no writable app data dir"),
    };
    if cfg!(target_os = "linux") {
        return Err(PassphraseRequired.into());
    }
    let master_key = if cfg!(target_os = "android") {
        load_or_create_wrapped_master_key(&dir, &KeystoreWrap)?
    } else {
        load_or_create_master_key(&dir.join(MASTER_KEY_FILE))?
    };
    Ok(Box::new(FileKeychain::new(dir, master_key)?))
}

/// The plain master key file of earlier builds (and of the non-Android fallback).
const MASTER_KEY_FILE: &str = "master.key";

/// The master key on Android, wrapped by a Keystore key that cannot be exported.
const WRAPPED_MASTER_KEY_FILE: &str = "master.key.wrapped";

/// Wraps and unwraps the master key with a key the platform keeps for us.
trait KeyWrap {
    fn wrap(&self, plain: &[u8]) -> Result<Vec<u8>, String>;
    fn unwrap(&self, wrapped: &[u8]) -> Result<Vec<u8>, String>;
}

/// Android Keystore, through `PinpointActivity` (see `KeystoreWrapper.java`).
struct KeystoreWrap;

impl KeyWrap for KeystoreWrap {
    fn wrap(&self, plain: &[u8]) -> Result<Vec<u8>, String> {
        crate::platform::android_keystore_wrap(plain)
    }

    fn unwrap(&self, wrapped: &[u8]) -> Result<Vec<u8>, String> {
        crate::platform::android_keystore_unwrap(wrapped)
    }
}

/// Load the Android master key from `dir`, or create it. Only the wrapped form
/// is written to disk.
///
/// A plain `master.key` from an earlier build is migrated: the same key bytes
/// are wrapped, the wrapped file is read back and checked, and only then is the
/// plain file removed. An unopenable wrapped key is an error, and it is never
/// replaced by a new key, because a new key would orphan every entry. A refused
/// wrap writes nothing, so the key is never stored in plain form.
fn load_or_create_wrapped_master_key(dir: &Path, wrap: &dyn KeyWrap) -> Result<[u8; 32]> {
    std::fs::create_dir_all(dir).map_err(|e| anyhow::anyhow!("create dir: {e}"))?;
    let wrapped_path = dir.join(WRAPPED_MASTER_KEY_FILE);
    let plain_path = dir.join(MASTER_KEY_FILE);

    if wrapped_path.exists() {
        let blob =
            std::fs::read(&wrapped_path).map_err(|e| anyhow::anyhow!("read wrapped key: {e}"))?;
        let plain = wrap
            .unwrap(&blob)
            .map_err(|e| anyhow::anyhow!("the wrapped keychain key cannot be opened: {e}"))?;
        let key = key_from_bytes(&plain)?;
        // A plain copy left by an interrupted migration must not outlive the wrapped one.
        remove_if_present(&plain_path)?;
        return Ok(key);
    }

    let key: [u8; 32] = if plain_path.exists() {
        let bytes =
            std::fs::read(&plain_path).map_err(|e| anyhow::anyhow!("read master key: {e}"))?;
        key_from_bytes(&bytes)?
    } else {
        rand::thread_rng().gen()
    };

    let blob = wrap
        .wrap(&key)
        .map_err(|e| anyhow::anyhow!("the keychain key cannot be wrapped: {e}"))?;
    write_file_atomically(&wrapped_path, &blob)?;
    let stored =
        std::fs::read(&wrapped_path).map_err(|e| anyhow::anyhow!("read wrapped key: {e}"))?;
    let reopened = wrap
        .unwrap(&stored)
        .map_err(|e| anyhow::anyhow!("the wrapped keychain key does not open: {e}"))?;
    if reopened.as_slice() != key.as_slice() {
        bail!("the wrapped keychain key does not reopen to the same key");
    }
    remove_if_present(&plain_path)?;
    Ok(key)
}

fn key_from_bytes(bytes: &[u8]) -> Result<[u8; 32]> {
    <[u8; 32]>::try_from(bytes).map_err(|_| anyhow::anyhow!("master key has the wrong length"))
}

fn remove_if_present(path: &Path) -> Result<()> {
    if path.exists() {
        std::fs::remove_file(path).map_err(|e| anyhow::anyhow!("remove plain master key: {e}"))?;
    }
    Ok(())
}

/// Write `bytes` to a temporary file beside `path`, flush it, and rename it over
/// `path`, so a crash never leaves a half-written key.
fn write_file_atomically(path: &Path, bytes: &[u8]) -> Result<()> {
    use std::io::Write;
    let tmp = path.with_extension("tmp");
    {
        let mut file =
            std::fs::File::create(&tmp).map_err(|e| anyhow::anyhow!("write key: {e}"))?;
        file.write_all(bytes)
            .map_err(|e| anyhow::anyhow!("write key: {e}"))?;
        file.sync_all()
            .map_err(|e| anyhow::anyhow!("write key: {e}"))?;
    }
    std::fs::rename(&tmp, path).map_err(|e| anyhow::anyhow!("write key: {e}"))
}

/// Open the passphrase keychain in `dir`.
///
/// The master key is derived from `passphrase` with Argon2id and a random
/// 16-byte salt in `dir/keychain.salt`. Neither the passphrase nor the key is
/// stored. The first open creates the salt and a check entry. Later opens
/// return [`WrongPassphrase`] unless the passphrase derives the same key.
pub fn open_with_passphrase(dir: PathBuf, passphrase: &str) -> Result<Box<dyn Keychain>> {
    if passphrase.chars().count() < MIN_PASSPHRASE_CHARS {
        bail!("the passphrase must be at least {MIN_PASSPHRASE_CHARS} characters");
    }
    std::fs::create_dir_all(&dir).map_err(|e| anyhow::anyhow!("create dir: {e}"))?;
    let salt_path = dir.join(PASSPHRASE_SALT_FILE);
    let salt: [u8; 16] = match std::fs::read(&salt_path) {
        Ok(bytes) => <[u8; 16]>::try_from(bytes.as_slice())
            .map_err(|_| anyhow::anyhow!("keychain salt is corrupt"))?,
        Err(_) => {
            let salt: [u8; 16] = rand::thread_rng().gen();
            std::fs::write(&salt_path, salt)
                .map_err(|e| anyhow::anyhow!("write keychain salt: {e}"))?;
            salt
        }
    };
    let keychain = FileKeychain::new(dir, derive_passphrase_key(passphrase, &salt)?)?;
    if keychain.contains(PASSPHRASE_CHECK_NAME)? {
        let check = keychain
            .get(PASSPHRASE_CHECK_NAME)
            .map_err(|_| anyhow::Error::from(WrongPassphrase))?;
        if check != PASSPHRASE_CHECK_VALUE {
            return Err(WrongPassphrase.into());
        }
    } else {
        keychain.set(PASSPHRASE_CHECK_NAME, PASSPHRASE_CHECK_VALUE, true)?;
    }
    Ok(Box::new(keychain))
}

/// Whether a passphrase has been set in `dir`, so the next open asks for it
/// rather than creating one.
pub fn passphrase_is_set(dir: &std::path::Path) -> bool {
    dir.join(PASSPHRASE_SALT_FILE).exists()
}

/// Argon2id with the crate defaults, the same parameters as account passwords.
fn derive_passphrase_key(passphrase: &str, salt: &[u8]) -> Result<[u8; 32]> {
    let mut key = [0u8; 32];
    argon2::Argon2::default()
        .hash_password_into(passphrase.as_bytes(), salt, &mut key)
        .map_err(|e| anyhow::anyhow!("derive keychain key: {e}"))?;
    Ok(key)
}

/// Load the fallback master key from `path`, generating and persisting a
/// fresh 256-bit key on first use.
fn load_or_create_master_key(path: &std::path::Path) -> Result<[u8; 32]> {
    if let Ok(bytes) = std::fs::read(path) {
        if let Ok(key) = <[u8; 32]>::try_from(bytes.as_slice()) {
            return Ok(key);
        }
    }
    let key: [u8; 32] = rand::thread_rng().gen();
    std::fs::write(path, key).map_err(|e| anyhow::anyhow!("write master key: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
    }
    Ok(key)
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
    fn fallback_policy_matches_the_platform() {
        let dir = std::env::temp_dir().join(format!("pinpoint-fallback-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let result = open_fallback(Some(dir.clone()));
        if cfg!(windows) {
            assert!(
                result.is_err(),
                "Windows must not fall back to a file store"
            );
            assert!(
                !dir.exists(),
                "no app-data folder or key file may be created"
            );
        } else if cfg!(target_os = "linux") {
            let error = result.err().expect("Linux asks for a passphrase");
            assert!(
                error.downcast_ref::<PassphraseRequired>().is_some(),
                "{error}"
            );
            assert!(
                !dir.join("master.key").exists(),
                "no plain key file on Linux"
            );
        } else if cfg!(target_os = "macos") {
            assert!(result.is_err(), "macOS must not fall back to a file store");
            assert!(
                !dir.exists(),
                "no app-data folder or key file may be created"
            );
        } else if cfg!(target_os = "android") {
            // The Keystore call only works on a device. Whatever it answers, no plain
            // key may be written.
            assert!(
                !dir.join("master.key").exists(),
                "no plain key file on Android"
            );
        } else {
            assert!(result.is_ok(), "other platforms keep the file fallback");
            assert!(dir.join("master.key").exists());
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Stands in for Android Keystore: XOR with a fixed pad. It is not secure, but
    /// it has the same shape, a blob that opens only through the wrapper.
    struct PadWrap {
        refuse: bool,
    }

    impl KeyWrap for PadWrap {
        fn wrap(&self, plain: &[u8]) -> Result<Vec<u8>, String> {
            if self.refuse {
                return Err("Keystore refused".to_string());
            }
            Ok(plain.iter().map(|byte| byte ^ 0x5a).collect())
        }

        fn unwrap(&self, wrapped: &[u8]) -> Result<Vec<u8>, String> {
            if self.refuse {
                return Err("Keystore refused".to_string());
            }
            Ok(wrapped.iter().map(|byte| byte ^ 0x5a).collect())
        }
    }

    #[test]
    fn android_master_key_is_stored_only_wrapped() {
        let dir = std::env::temp_dir().join(format!("pinpoint-wrap-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let wrap = PadWrap { refuse: false };
        let key = load_or_create_wrapped_master_key(&dir, &wrap).unwrap();
        assert!(dir.join(WRAPPED_MASTER_KEY_FILE).exists());
        assert!(!dir.join(MASTER_KEY_FILE).exists());
        for entry in std::fs::read_dir(&dir).unwrap() {
            let raw = std::fs::read(entry.unwrap().path()).unwrap();
            assert!(!raw.windows(key.len()).any(|w| w == key.as_slice()));
        }
        assert_eq!(load_or_create_wrapped_master_key(&dir, &wrap).unwrap(), key);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn plain_master_key_from_an_earlier_android_build_is_wrapped() {
        let dir = std::env::temp_dir().join(format!("pinpoint-wrap-old-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(MASTER_KEY_FILE), [9u8; 32]).unwrap();
        let wrap = PadWrap { refuse: false };
        let key = load_or_create_wrapped_master_key(&dir, &wrap).unwrap();
        assert_eq!(key, [9u8; 32], "the same key bytes survive the migration");
        assert!(
            !dir.join(MASTER_KEY_FILE).exists(),
            "the plain copy is removed"
        );
        assert!(dir.join(WRAPPED_MASTER_KEY_FILE).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_unopenable_wrapped_key_is_an_error_not_a_new_key() {
        let dir = std::env::temp_dir().join(format!("pinpoint-wrap-bad-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(WRAPPED_MASTER_KEY_FILE), [1u8; 40]).unwrap();
        // The wrapper opens the blob, but to 40 bytes, which is not a key.
        let wrap = PadWrap { refuse: false };
        assert!(load_or_create_wrapped_master_key(&dir, &wrap).is_err());
        assert_eq!(
            std::fs::read(dir.join(WRAPPED_MASTER_KEY_FILE)).unwrap(),
            vec![1u8; 40],
            "the unopenable blob is left in place"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_refused_wrap_writes_no_key_at_all() {
        let dir =
            std::env::temp_dir().join(format!("pinpoint-wrap-refused-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let wrap = PadWrap { refuse: true };
        assert!(load_or_create_wrapped_master_key(&dir, &wrap).is_err());
        assert!(!dir.join(WRAPPED_MASTER_KEY_FILE).exists());
        assert!(!dir.join(MASTER_KEY_FILE).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn passphrase_keychain_reopens_only_with_the_right_passphrase() {
        let dir = std::env::temp_dir().join(format!("pinpoint-pass-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let passphrase = "correct horse battery";

        let kc = open_with_passphrase(dir.clone(), passphrase).unwrap();
        kc.set("location_key", b"kept", false).unwrap();
        drop(kc);

        let again = open_with_passphrase(dir.clone(), passphrase).unwrap();
        assert_eq!(again.get("location_key").unwrap(), b"kept");
        drop(again);

        let error = open_with_passphrase(dir.clone(), "a different phrase")
            .err()
            .expect("wrong passphrase");
        assert!(error.downcast_ref::<WrongPassphrase>().is_some(), "{error}");

        // The passphrase itself is written nowhere in the folder.
        for entry in std::fs::read_dir(&dir).unwrap() {
            let raw = std::fs::read(entry.unwrap().path()).unwrap();
            assert!(!raw
                .windows(passphrase.len())
                .any(|w| w == passphrase.as_bytes()));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn passphrase_must_be_long_enough() {
        let dir = std::env::temp_dir().join(format!("pinpoint-short-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(open_with_passphrase(dir.clone(), "short").is_err());
        assert!(
            !dir.join(PASSPHRASE_SALT_FILE).exists(),
            "no salt is written for a refused passphrase"
        );
        let _ = std::fs::remove_dir_all(&dir);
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
}
