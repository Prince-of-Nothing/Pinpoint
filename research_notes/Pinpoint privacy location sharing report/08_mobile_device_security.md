# Mobile Device Security Architecture: Android and iOS Platform Security for Application Secrets and User Data

Scope: platform security features relevant to a location-sharing app (stored locations, auth tokens, user credentials). Every fact carries an inline source URL. Missing data is marked as a gap; nothing is fabricated.

## Key Question 1: What is Android Keystore and how does it provide hardware-backed key storage (TEE, StrongBox)?

### Takeaway
Android Keystore stores an app's cryptographic keys in a container where key material never enters the app process and can be bound to secure hardware (a Trusted Execution Environment or a StrongBox secure element) so it cannot be extracted even if the Android OS is compromised.

### Cited Findings
- Android Keystore stores cryptographic keys in a container to make them harder to extract; key material remains non-exportable, and keys can be restricted to authorized uses (algorithms, modes, padding, digests, user authentication). — [Android Keystore system](https://developer.android.com/privacy-and-security/keystore)
- Key material never enters the application process; cryptographic operations are performed by a system process, so a compromised app process can use a key but cannot extract its material. — [Android Keystore system — Extraction prevention](https://developer.android.com/privacy-and-security/keystore)
- Key material can be bound to secure hardware (Trusted Execution Environment / TEE, or Secure Element / SE); when enabled, it is never exposed outside secure hardware, protecting against OS compromise or reading of internal storage (though keys can still be *used* on the device). — [Android Keystore system — Extraction prevention](https://developer.android.com/privacy-and-security/keystore)
- For apps targeting Android 10 (API 29)+, `KeyInfo.getSecurityLevel()` returning `TRUSTED_ENVIRONMENT` or `STRONGBOX` indicates the key resides in secure hardware; on API 28 and lower, `KeyInfo.isInsideSecurityHardware()`. — [Android Keystore system — Extraction prevention](https://developer.android.com/privacy-and-security/keystore)
- StrongBox KeyMint (Android 9 / API 28+) is a KeyMint HAL backed by StrongBox — an embedded secure element or integrated Secure Enclave providing stronger isolation and tamper resistance than the TEE. It must contain its own CPU, secure storage, a true random-number generator, tamper/sideloading resistance, a secure timer, and a reboot notification pin. — [Android Keystore system — StrongBox KeyMint secure element](https://developer.android.com/privacy-and-security/keystore)
- StrongBox supported algorithms: RSA 2048, AES 128 and 256, ECDSA/ECDH P-256, HMAC-SHA256 (8–64 byte keys), Triple DES. — [Android Keystore system — StrongBox KeyMint secure element](https://developer.android.com/privacy-and-security/keystore)
- Check StrongBox availability with `FEATURE_STRONGBOX_KEYSTORE`; prefer it with `KeyGenParameterSpec.Builder.setIsStrongBoxBacked(true)` (generation) or `KeyProtection.Builder.setIsStrongBoxBacked(true)` (import). `StrongBoxUnavailableException` is thrown if the algorithm/size is unsupported. — [Android Keystore system — Use StrongBox KeyMint](https://developer.android.com/privacy-and-security/keystore)
- Android 9+ supports importing encrypted keys into the keystore via an ASN.1 `SecureKeyWrapper`; the Keymaster decrypts inside the keystore so plaintext never appears in host memory (requires Keymaster 4+). — [Android Keystore system — Import encrypted keys into secure hardware](https://developer.android.com/privacy-and-security/keystore)
- Keys can require user authentication (lock screen PIN/pattern/password or biometric) via `setUserAuthenticationParameters()`, authorized either for a time duration or per cryptographic operation using `BiometricPrompt.CryptoObject`. — [Android Keystore system — Require user authentication for key use](https://developer.android.com/privacy-and-security/keystore)
- `KeyChain` API (system-wide, user-chosen credentials) vs Android Keystore provider (per-app, app-only credentials). — [Android Keystore system — Choose between a keychain and the Android Keystore provider](https://developer.android.com/privacy-and-security/keystore)

### Inferences
- A location-sharing app should wrap location-history and auth-token encryption keys in Android Keystore, preferably StrongBox-backed, so the keys survive an OS compromise and cannot be exfiltrated from the device.
- StrongBox is slower, more resource-constrained, and supports fewer concurrent operations; Android explicitly says it is not necessary for most apps, so its use should be matched to the app's threat model.

### Gaps
- No published statistic on what percentage of Android devices ship with StrongBox-capable hardware; support varies by OEM and device tier.
- No public figure on the rate of Android Keystore key-extraction attacks in the wild.

## Key Question 2: What is iOS Keychain and how does it secure app secrets (Keychain access groups, Data Protection classes)?

### Takeaway
iOS Keychain is an encrypted SQLite database managed by the `securityd` daemon that stores passwords, keys, and tokens; each item's secret value is encrypted with a per-row key handled through the Secure Enclave, and access is gated by Data Protection classes and access-group entitlements enforced through code signing.

### Cited Findings
- Keychain items are encrypted with two AES-256-GCM keys: a table key (metadata) and a per-row key (secret value). The metadata key is protected by the Secure Enclave and cached in the Application Processor; the secret key always requires a round trip through the Secure Enclave. — [Apple Platform Security: Keychain data protection](https://support.apple.com/guide/security/keychain-data-protection-secb0694df1a/web)
- The `securityd` daemon decides which keychain items each process/app may access, querying the app's `keychain-access-groups`, `application-identifier`, and `application-group` entitlements. — [Apple Platform Security: Keychain data protection — Overview](https://support.apple.com/guide/security/keychain-data-protection-secb0694df1a/web)
- Keychain items can be shared only between apps from the same developer; access groups use a prefix allocated via the Apple Developer Program, enforced through code signing, provisioning profiles, and the Apple Developer Program. — [Apple Platform Security: Keychain data protection — Overview](https://support.apple.com/guide/security/keychain-data-protection-secb0694df1a/web)
- Keychain data protection classes include `kSecAttrAccessibleWhenUnlocked`, `kSecAttrAccessibleAfterFirstUnlock`, `kSecAttrAccessibleAlways`, and `kSecAttrAccessibleWhenPasscodeSetThisDeviceOnly`. — [Apple Platform Security: Keychain data protection — class table](https://support.apple.com/guide/security/keychain-data-protection-secb0694df1a/web)
- "This device only" keychain classes do not sync to iCloud Keychain, are not backed up, are not included in escrow keybags, and are rendered useless if the passcode is removed or reset (class keys discarded). — [Apple Platform Security: Keychain data protection](https://support.apple.com/guide/security/keychain-data-protection-secb0694df1a/web)
- Other classes have "This device only" counterparts protected with the device UID in backups, making them useless if restored to a different device. — [Apple Platform Security: Keychain data protection](https://support.apple.com/guide/security/keychain-data-protection-secb0694df1a/web)
- Access control lists (ACLs) can require biometric (Face ID/Touch ID) or passcode authentication, or require that biometric enrollment has not changed since the item was added; ACLs are evaluated inside the Secure Enclave and released to the kernel only if constraints are met. — [Apple Platform Security: Keychain data protection — Keychain access control](https://support.apple.com/guide/security/keychain-data-protection-secb0694df1a/web)
- OWASP MASTG: Keychain items are protected by Data Protection classes (`kSecAttrAccessible*`) independent of the access group. — [MASTG-KNOW-0126: Keychain Access Groups](https://mas.owasp.org/MASTG/knowledge/ios/MASVS-PLATFORM/MASTG-KNOW-0126)

### Inferences
- A location-sharing app should store auth tokens and location-encryption keys in the Keychain with `kSecAttrAccessibleWhenUnlocked` + `ThisDeviceOnly` + a biometric ACL, so the data is decryptable only when the device is unlocked and cannot be restored to another device.
- Keychain access groups only work within one developer's team, so a location-sharing app cannot share secrets with unrelated third-party apps via the Keychain.

### Gaps
- No published figure on what fraction of iOS Keychain items use each protection class.
- No public data on Secure Enclave keychain round-trip latency at scale.

## Key Question 3: What are biometric authentication options on Android (BiometricPrompt, FingerprintManager) and iOS (Face ID, Touch ID, LocalAuthentication)?

### Takeaway
Android provides `BiometricPrompt` (API 28+, a system-provided dialog replacing the deprecated `FingerprintManager`) with strong/weak biometric and device-credential authenticators; iOS provides `LocalAuthentication` with Face ID/Touch ID/Optic ID via policies such as `deviceOwnerAuthenticationWithBiometrics`, with matching performed in the Secure Enclave.

### Cited Findings
- `BiometricPrompt` manages a system-provided biometric dialog and requires `Manifest.permission.USE_BIOMETRIC`. — [BiometricPrompt API reference](https://developer.android.com/reference/android/hardware/biometrics/BiometricPrompt)
- `authenticate(CryptoObject, ...)` binds biometric authentication to a cryptographic operation; per the Android CDD, only biometric authenticators meeting the "Strong" requirements may integrate with Keystore for related cryptographic operations. — [BiometricPrompt API reference — authenticate(CryptoObject)](https://developer.android.com/reference/android/hardware/biometrics/BiometricPrompt)
- `BiometricManager.Authenticators` defines `BIOMETRIC_STRONG`, `BIOMETRIC_WEAK`, and `DEVICE_CREDENTIAL`, combinable via bitwise OR. — [BiometricManager.Authenticators API reference](https://developer.android.com/reference/android/hardware/biometrics/BiometricManager.Authenticators)
- `FingerprintManager` is deprecated; `BiometricPrompt` shows a system-provided dialog and encompasses more sensor types than fingerprint. — [FingerprintManager class (deprecated)](https://learn.microsoft.com/en-nz/dotnet/api/android.hardware.fingerprints.fingerprintmanager?view=net-android-35.0); [One Biometric API Over all Android](https://android-developers.googleblog.com/2019/10/one-biometric-api-over-all-android.html)
- Biometric lockout: after 5 failed attempts the API is locked out for 30 seconds; repeated lockouts lead to permanent lockout until strong authentication (PIN/pattern/password). — [BiometricPrompt constants — BIOMETRIC_ERROR_LOCKOUT / BIOMETRIC_ERROR_LOCKOUT_PERMANENT](https://developer.android.com/reference/android/hardware/biometrics/BiometricPrompt)
- iOS `LocalAuthentication` supports biometric authentication such as Face ID, Touch ID, and Optic ID. — [Local Authentication | Apple Developer Documentation](https://developer.apple.com/documentation/localauthentication)
- `LAPolicy.deviceOwnerAuthenticationWithBiometrics` authenticates with biometrics; evaluation fails if Touch ID/Face ID is unavailable or not enrolled, or after too many failed attempts. — [LAPolicy.deviceOwnerAuthenticationWithBiometrics](https://developer.apple.com/documentation/localauthentication/lapolicy/deviceownerauthenticationwithbiometrics)
- To read keychain items protected by Face ID/Touch ID, use the Security and LocalAuthentication frameworks and obtain biometric permission before accessing the item. — [Apple: Accessing Keychain Items with Face ID or Touch ID](https://developer.apple.com/documentation/localauthentication/accessing-keychain-items-with-face-id-or-touch-id.md)
- Apps using Face ID must include a Face ID usage description string in `Info.plist` (`NSFaceIDUsageDescription`). — [Apple: Logging a User into Your App with Face ID or Touch ID](https://developer.apple.com/documentation/localauthentication/logging-a-user-into-your-app-with-face-id-or-touch-id)

### Inferences
- A location-sharing app should gate unlocking/viewing of shared locations behind biometric authentication and bind the underlying encryption key to that authentication (Android `BiometricPrompt.CryptoObject` + Keystore user-auth; iOS Secure Enclave Keychain ACL) so the key is unusable without a fresh biometric.
- On Android, weak biometrics (convenience face) should not be trusted for high-value crypto; use `BIOMETRIC_STRONG` for Keystore integration, since weak sensors are explicitly barred from Keystore-bound crypto per the CDD.

### Gaps
- Apple does not publish Face ID/Touch ID false-match or false-reject rates in the sources reviewed.
- Android biometric strength classifications (Strong vs Weak) are OEM-declared; no public dataset classifies specific sensors.

## Key Question 4: What is app sandboxing on Android and iOS and how does it isolate application data?

### Takeaway
Both platforms isolate apps via a kernel-enforced sandbox: Android assigns each app a unique UID and runs it in its own process under a Linux Application Sandbox (strengthened by SELinux mandatory access control and seccomp-bpf); iOS runs third-party apps in sandboxes via the XNU kernel so apps cannot access other apps' files or memory.

### Cited Findings
- Android assigns a unique UID to each app and runs it in its own process; the kernel-level Application Sandbox is enforced through Linux user/group IDs, so by default apps cannot interact with each other or access most of the OS. — [Android Application Sandbox](https://source.android.com/docs/security/app-sandbox)
- Android 9 (API 28): nonprivileged apps run in individual SELinux sandboxes (per-app MAC), preventing apps from overriding safe defaults or making their data world-accessible. — [Android Application Sandbox — Protections](https://source.android.com/docs/security/app-sandbox)
- Android 6 (API 24): for `targetSdkVersion >= 24`, default permissions on an app's home directory changed from 751 to 700. — [Android Application Sandbox — Protections](https://source.android.com/docs/security/app-sandbox)
- Android 8 (API 26): all apps run with a seccomp-bpf filter limiting the syscalls apps may use. — [Android Application Sandbox — Protections](https://source.android.com/docs/security/app-sandbox)
- Breaking out of a properly configured Android Application Sandbox generally requires compromising the Linux kernel; individual protections are not invulnerable, so defense-in-depth matters. — [Android Application Sandbox — Protections](https://source.android.com/docs/security/app-sandbox)
- iOS: all third-party apps are sandboxed to prevent apps from gathering or modifying information stored by other apps or from changing the device. — [Apple: Security of runtime process in iOS, iPadOS, and visionOS — Sandboxing](https://support.apple.com/guide/security/security-of-runtime-process-sec15bfe098e/web)
- iOS gives each app a unique home directory, randomly assigned at install; iOS isolation works through the XNU kernel protection system, with different UIDs isolated at the kernel level (cannot access each other's memory or files). — [App sandboxing mechanism](https://itsectr.com/en/knowledge/other/app-sandbox); [centerconsulting code library](https://centerconsulting.com/code-library/concepts/app-sandboxing)

### Inferences
- Sandboxing means a compromised location-sharing app cannot directly read another app's stored locations or tokens; inter-app data sharing must use platform-sanctioned channels (Android content providers/file URIs; iOS app groups).
- Sandboxing does not protect an app's own data from a compromised OS or from a rooted/jailbroken device.

### Gaps
- No comparative quantitative data on sandbox-escape frequency for Android vs iOS.

## Key Question 5: What are platform-specific secure storage APIs (Android EncryptedSharedPreferences, iOS Keychain services)?

### Takeaway
Android's `EncryptedSharedPreferences` (androidx.security:crypto) wraps SharedPreferences with AES-256-GCM for values and AES-256-SIV for keys, backed by a `MasterKey` generated in Android Keystore; iOS Keychain Services (Security framework) stores small sensitive blobs (certificates, tokens) encrypted by default, gated by Data Protection classes and access control.

### Cited Findings
- `EncryptedSharedPreferences` encrypts preference values with AES-256-GCM and keys with AES-256-SIV. — [EncryptedSharedPreferences API reference](https://developer.android.com/reference/androidx/security/crypto/EncryptedSharedPreferences); [EncryptedSharedPreferences.java source](https://android.googlesource.com/platform/frameworks/support/+/8d4dee36b185eb647753338de4e161bebaeff24d/security/security-crypto/src/main/java/androidx/security/crypto/EncryptedSharedPreferences.java)
- The master key is generated in Android Keystore by default (`MasterKey.Builder(...).setKeyScheme(MasterKey.KeyScheme.AES256_GCM).build()`). — [EncryptedSharedPreferences API reference](https://developer.android.com/reference/androidx/security/crypto/EncryptedSharedPreferences)
- `MasterKeys.getOrCreate` / `MasterKeys.AES256_GCM_SPEC` is the older pattern (`MasterKeys` is deprecated in favor of direct `MasterKey.Builder` usage). — [How to create masterKey after MasterKeys deprecated](https://stackoverflow.com/questions/62498977/how-to-create-masterkey-after-masterkeys-deprecated-in-android)
- iOS Keychain Services allows securely storing small chunks of sensitive info (certificates, tokens) and is encrypted by default. — [React Native Security — Keychain Services](https://reactnative.dev/docs/0.80/security); [iOS shared-preferences equivalent](https://stackoverflow.com/questions/21176201/is-there-an-android-sharedpreferences-equivalent-in-ios-to-save-credentials-use)
- For larger files or more control, Android apps combine Android Keystore with a crypto library (e.g., Tink) rather than `EncryptedSharedPreferences`. — [From EncryptedSharedPreferences to DataStore, Tink, and Keystore](https://medium.com/@math.perroud/from-encryptedsharedpreferences-to-datastore-tink-and-keystore-in-a-kmp-credential-store-e4aef3b6149d)

### Inferences
- A location-sharing app can store auth tokens and a recent location cache in `EncryptedSharedPreferences` (Android) or Keychain Services (iOS) instead of plain `SharedPreferences`/`UserDefaults`.
- On Android, `EncryptedSharedPreferences`'s master key inherits Keystore's extraction protection; on iOS, the Data Protection class chosen for the item controls when it is decryptable (e.g., only after first unlock).

### Gaps
- The official `EncryptedSharedPreferences` developer guide (not the API reference) returned a 404 during research; no authoritative current Google recommendation statement (EncryptedSharedPreferences vs. DataStore/Tink) was verified from a primary source, so this point is secondary-sourced.

## Key Question 6: What are the security implications of rooting/jailbreaking for app data protection?

### Takeaway
Rooting (Android) and jailbreaking (iOS) bypass OS security restrictions (code signing, sandbox, secure boot) and grant admin-level access, so platform protections (Keystore/Keychain encryption, sandbox isolation) can no longer be trusted to protect app secrets on such devices.

### Cited Findings
- Jailbreaking (iOS) or rooting (Android) bypasses built-in security restrictions, exposing the device to malware and other threats. — [Promon: Rooting and jailbreaking](https://promon.io/mobile-attack-vector-library/rooting-and-jailbreaking)
- A jailbroken iOS device involves an exploit chain that disables code signing enforcement and sandbox restrictions, allowing unsigned code and tweaks to run. — [NHIMG: Rooted, Jailbroken and Emulated Devices](https://nhimg.org/rooted-jailbroken-and-emulated-devices-guide)
- Rooting lets users modify system files, install otherwise-restricted apps, and replace the OS; apps running as root can access other apps' data. — [Median: Security risks of apps on jailbroken/rooted devices](https://median.co/blog/security-risks-apps-on-jailbroken-rooted-devices); [Kaspersky: Rooting and Jailbreaking](https://www.kaspersky.com/blog/rooting-and-jailbreaking/1979/)
- Security mechanisms that may be bypassed include Secure Boot and Data Execution Prevention. — [ESET: Jailbreaking and rooting exposed](https://eset.com/blog/en/home-topics/device-protection/jailbreaking-rooting-risks)
- App keys and data are at risk on jailbroken/rooted devices because the OS can no longer be trusted to enforce isolation or encryption. — [Intertrust: Don't rely on the OS](https://intertrust.com/blog/dont-rely-on-the-os)

### Inferences
- A location-sharing app cannot rely on Keystore/Keychain/Data Protection to protect stored locations or auth tokens on a rooted/jailbroken device; it should implement root/jailbreak detection and treat such devices as a risk signal (e.g., limit functionality or refuse to run).
- Root/jailbreak detection is not foolproof and can be bypassed by a determined attacker, so it should be a signal, not a guarantee.

### Gaps
- No published statistic on what fraction of location-sharing app users run rooted or jailbroken devices.
- No public data on the effectiveness rate of root/jailbreak detection libraries.

## Key Question 7: What is key wrapping and key derivation (PBKDF2, Argon2id) for mobile key management?

### Takeaway
Key wrapping encrypts/protects cryptographic keys with a key-wrapping key using approved modes; key derivation converts a user password/PIN into a key via iterative or memory-hard KDFs such as PBKDF2 (NIST SP 800-132) and Argon2id, which slow brute-force attacks on a compromised device.

### Cited Findings
- NIST SP 800-63B lists suitable key derivation functions including PBKDF2 [SP 800-132] and Balloon, and references memory-hard functions. — [NIST SP 800-63B](https://pages.nist.gov/800-63-3/sp800-63b.html)
- NIST SP 800-132 is the Recommendation for Password-Based Key Derivation (PBKDF2). — [NIST SP 800-132 public comments](https://csrc.nist.gov/csrc/media/Projects/crypto-publication-review-project/documents/initial-comments/sp800-132-initial-public-comments-2023.pdf)
- NIST SP 800-38F specifies block-cipher modes for key wrapping (confidentiality and integrity of keys). — [NIST SP 800-38F](https://csrc.nist.gov/pubs/sp/800/38/f/final)
- CSRC glossary: a key-wrapping key is a symmetric key used with a key-wrapping algorithm to protect keying material. — [CSRC Glossary: key-wrapping key](https://csrc.nist.gov/glossary/term/key_wrapping_key)
- Public comments on SP 800-132 suggest adding memory-hard/cache-hard KDFs such as Argon2id because of GPU/FPGA/ASIC attacks on fast hashes. — [NIST SP 800-132 public comments](https://csrc.nist.gov/csrc/media/Projects/crypto-publication-review-project/documents/initial-comments/sp800-132-initial-public-comments-2023.pdf)
- Android Keystore supports key wrapping via `KeyProperties.PURPOSE_WRAP_KEY` for secure key import into the keystore (Keymaster 4+, Android 9+). — [Android Keystore system — Import encrypted keys into secure hardware](https://developer.android.com/privacy-and-security/keystore)

### Inferences
- A location-sharing app deriving an encryption key from a user PIN/password should use PBKDF2 with a high iteration count or, preferably, a memory-hard KDF such as Argon2id, to slow brute-force if the device or its backup is compromised.
- Key wrapping can protect a data-encryption key with a key-encryption key held in Android Keystore / iOS Keychain, permitting key rotation without re-encrypting all stored location data.

### Gaps
- NIST SP 800-63B KDF guidance is general, not mobile-specific; no published PBKDF2 iteration-count recommendation specific to mobile was found in the sources reviewed.
- No public figure on Argon2id adoption in mobile key-management implementations.
