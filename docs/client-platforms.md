# Client platforms: what each one does

Pinpoint ships one Rust crate to four client surfaces. This page is the parity
matrix: for each capability, what the desktop, web, Android and iOS clients do today,
and what is still missing. It is checked against the code and the existing docs, not
written from plans. **Not verified** means the behaviour has not been run on that
platform, so no claim is made.

Last reviewed: 2026-12-03 (Beta, after commit `05a4fdb3`).

Status key: **Yes** built, with the function or file named · **Partial** built with a
stated gap · **No** not built · **Stub** the call compiles and reports nothing useful ·
**Not verified** not checked on that platform.

## Build and packaging

| Surface | How it is built | Release artifact | Built on pull requests |
|---|---|---|---|
| Desktop (Windows, Linux, macOS) | `cargo build --locked` | Zips from `release.yml` (`windows`, `linux`, `macos` jobs) | Yes: `rust`, `client-macos`, `release-windows` in `ci.yml` |
| Desktop (FreeBSD) | `cargo check --locked --target x86_64-unknown-freebsd` passes for `pinpoint-server`, `pinpoint-desktop` and `pinpoint-migrate` (2026-12-15) | None | No. Compiled only: no FreeBSD machine was available to run it. OpenBSD and NetBSD are not checked |
| Web | The server embeds the web client; `web/app` is plain JavaScript | Inside the server zips | Yes: `web-tests`, `web-live`, `wasm` in `ci.yml` |
| Android | `cargo-apk` and the Gradle wrapper in `android/` (ADR 0017) | Signed APK from `release.yml` (`apk` job) | No |
| iOS | `cargo-xcodebuild` (`ios/README.md`) | Unsigned IPA from `release.yml` (`ios` job, macOS runner) | No |

Gap: Android and iOS are built only in the release workflow, so a build break in
either is found at release time, not on the pull request that caused it.

## Capabilities

| Capability | Desktop | Web | Android | iOS |
|---|---|---|---|---|
| Sign in, sessions, MFA | Yes | Yes | Yes | Yes |
| Share my location (one fix) | Yes (`request_single_fix`) | Yes (browser geolocation) | Yes | Not verified |
| Show a planned route to chosen friends (ADR-0033) | Yes | No: neither shows nor creates routes | Not verified: same screens as desktop | Not verified |
| Background location sharing | Not applicable | Not applicable | Yes: foreground service started by `android_start_background_location` | **Stub**: `background location is Android-only`. The iOS purpose string exists in `ios/Info.plist`, but no background mode is declared and nothing starts background updates |
| Battery saver for background sharing | Not applicable | Not applicable | Partial: the background service writes `battery.json` when it starts and at each fix. It compiles against the Android 35 platform jar; it has not run on a device | No: no battery reading, so the 20% rule never fires |
| Place arrival and leave alerts | Partial: checked while the app is open | Not verified | Partial: checked while the app is open | Not verified |
| Saved bookmarks | Partial: on-device JSON in the app data folder | Not verified | Partial: same module as desktop | Partial: `app_data_dir()` is `None` on iOS, so bookmarks are kept in memory and lost at quit |
| Secret storage | Partial: the `keyring` crate uses the OS keychain on native backends, and an encrypted file is the fallback when none is available (`src/security/keychain.rs`). Each OS backend needs a device check | Not applicable | Partial: same module | Not verified |
| Share text in | Not verified | Not verified | Yes (`android_shared_text`) | Not verified |
| Open an external link | Yes (`open_url`) | Not verified | Yes (`android_launch_uri`) | Not verified |
| Biometric unlock | No | No | Yes (`android_start_biometric`) | **Stub**: `biometric_supported` is Android-only |
| Block screenshots in sensitive screens | Stub | Not applicable | Yes (`enable_secure_window`) | Stub |
| Map | Native map (egui) and OSM hand-off | Web map with offline packs | Native map, plus a MapLibre WebView for offline maps (prototype; see `android/README.md`) | Native map |
| Offline map packs | Partial: installs from the server catalog | Yes: service worker and packs | Partial: Moldova pack prototype in the WebView | Not verified |
| Voice guidance | Not verified | Partial: browser speech synthesis, needs a device voice | No native speech | No native speech |
| SOS alert | Yes | Yes | Yes | Not verified |
| Screen reader support | **Not met**: egui screens expose almost no names (native clients) | Partial: see `ACCESSIBILITY.md` | **Not met**: TalkBack reads none of the native screens | Not verified |
| Update check | Yes (`src/update.rs`) | Not applicable | Not verified | Not verified |

## Known gaps before publishing

1. **iOS background location.** Declared only in the purpose string. Either implement
   it (background mode, location updates, and a check of the App Store rules) or drop
   the background option on iOS. Needs a Mac to verify.
2. **iOS data folder.** `platform::app_data_dir()` returns `None`, so bookmarks are not
   kept across launches. Needs an app-sandbox directory and a test on a Mac.
3. **Android battery level.** The background service writes `battery.json`, so the 20%
   rule applies while sharing runs. Check it on a device.
4. **Android and iOS builds on pull requests.** Neither compiles on a normal pull
   request. Add a check so a broken build is found when it is introduced.
5. **Secret storage docs.** The root `SECURITY.md` still says OS keychain integration is
   pending. The `keyring` crate is in use (`src/security/keychain.rs`), so that note is out
   of date. Correct it, and check each OS backend on a device.
6. **Accessibility.** The native clients do not meet WCAG 2.1 AA. The gaps and the
   order of fixes are in [`ACCESSIBILITY.md`](../ACCESSIBILITY.md).

## Keeping this page true

When a capability changes, change its row in the same commit. A cell may say **Yes**
only when a test or a recorded device check backs it, and the commit message names it.
`ios/README.md` and `src/main.rs` link here for platform-specific paths.
