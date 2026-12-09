# Pinpoint — Setup & Installation Guide

This guide installs the desktop client and runs the server from source. For the server and the
client on one computer, [`QUICKSTART.md`](../QUICKSTART.md) is shorter. For a server that other
people use, read [`DEPLOYMENT.md`](DEPLOYMENT.md). The Android and iOS builds are described below.

---

## 1. Requirements

### Desktop (Windows, Linux, macOS)

- Rust with cargo, from <https://rustup.rs>. Use the current stable toolchain.
- **Windows:** Visual Studio Build Tools 2022 with the "Desktop development with C++" workload, which provides `link.exe` and the Windows SDK.
- **Linux (Debian and Ubuntu):** `build-essential`, `pkg-config`, `libssl-dev`, `libgl1-mesa-dev`, `libfontconfig1-dev`, `libfreetype6-dev`, and the `libxcb-*` and `libxkbcommon-*` development packages that the window system needs.
- **macOS:** the Xcode Command Line Tools (`xcode-select --install`).

### Android

Android Studio or the command-line SDK, JDK 21, the Android SDK and NDK. The steps are in the
[README, "Android (Rust APK)"](../README.md#android-rust-apk) and in [`android/README.md`](../android/README.md).

### iOS

Xcode on a Mac. The iOS build is not part of the pull-request checks. The release workflow builds an
unsigned IPA on a macOS runner. [`docs/client-platforms.md`](client-platforms.md) lists what the iOS
client does and does not do yet.

---

## 2. Get the code

```powershell
git clone https://github.com/Prince-of-Nothing/Pinpoint.git
cd Pinpoint
```

---

## 3. Build and run the desktop client

```powershell
cargo build --locked
cargo run -- --backend http://127.0.0.1:8000
```

`cargo run` starts `pinpoint-desktop`, the default binary. If no server is running at that
address, the client starts in offline mode and shows the map with demo locations. To start a server
on the same computer, run `cargo run --bin pinpoint-server` in a second terminal (see QUICKSTART).

---

## 4. Android

Follow the README section and `android/README.md`. The Android emulator reaches the host at
`http://10.0.2.2:8080`. The APK is assembled by `android/gradlew`, not by `cargo-apk`.

---

## 5. iOS

The iOS client builds through `ios/` (see `ios/README.md`). Two things are not done yet: background
location is a stub, and bookmarks are kept in memory because the iOS data folder is not set up.
`docs/client-platforms.md` has the full table.

---

## 6. Containers and the full server

The server and its services run from the Dockerfiles in the repository root (`Dockerfile.server`,
`Dockerfile.service` and `Dockerfile.client`). The Docker Compose stack, the environment it needs
and the first-boot steps are in [`DEPLOYMENT.md`](DEPLOYMENT.md), section 3.

---

## 7. Verify the install

```powershell
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo build --locked
cargo test --locked
```

All four should finish without errors. [`TROUBLESHOOTING.md`](TROUBLESHOOTING.md) covers the
usual failures, and [`TESTING.md`](TESTING.md) lists every check.

---

## 8. Uninstall and local data

Delete the `target/` folder to remove the build output. The desktop client keeps its bookmarks in
`~/.pinpoint/bookmarks.json`; delete that file to remove them. On Android, uninstalling the app
removes its data.

---

## 9. Where the rest is documented

- [`QUICKSTART.md`](../QUICKSTART.md): run the server and the desktop client on one computer.
- [`DEPLOYMENT.md`](DEPLOYMENT.md): run a server for other people, and the release checklist.
- [`TESTING.md`](TESTING.md): the test layers and the Postgres tests.
- [`TROUBLESHOOTING.md`](TROUBLESHOOTING.md): common problems and their fixes.
- [`../CHANGELOG.md`](../CHANGELOG.md) and [`../RELEASE_NOTES.md`](../RELEASE_NOTES.md): what changed in each release.
