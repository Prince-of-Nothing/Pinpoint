# Pinpoint

**A privacy-first location-sharing platform for trusted friends.**

[Docs](docs/README.md) · [Wiki](https://github.com/Prince-of-Nothing/Pinpoint/wiki) · [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md) · [Accessibility](ACCESSIBILITY.md) · [Code of conduct](CODE_OF_CONDUCT.md)

Friendship does not grant access to anyone's location: each person explicitly
chooses who can see them, at what precision, and for how long. Every share can
be revoked, and recipients can see whether a location is fresh or stale.

**Current release: [4.0.0](https://github.com/Prince-of-Nothing/Pinpoint/blob/Alpha/RELEASE_NOTES.md)** - in active development and
not yet production-hardened. See the functional-state matrix and per-item
`[FEATURE]` / `[FIX]` flags in the release notes.

**Privacy, plainly:** messages are end to end encrypted. Location sharing is
not: the server stores each user's latest location so it can enforce shares
and precision, and the operator can read it. Your shares are still limited by
direction, precision and expiry. See [docs/PRIVACY.md](docs/PRIVACY.md).

---

## What works today

- **Accounts & sessions** — email/password (Argon2id), optional Google/GitHub OAuth, and
  anonymous device-bound accounts, opaque `HttpOnly` session cookies + CSRF, session
  list/revoke, logout-all, lockout, TOTP MFA.
- **E2E messages** — 1:1 text between accepted friends; X25519 + Ed25519 +
  AES-256-GCM with a ciphertext-only server, safety number and read receipts on
  web and native. ECIES, not the Signal Protocol; see
  [`docs/messaging.md`](docs/messaging.md).
- **Web UI at `/`** — map-first MapLibre GL JS + PMTiles UI (locally
  vendored) with one command bar (search, locate, opt-in Streets/Satellite/
  Offline basemaps with 3D buildings and terrain, and an avatar menu for
  account, theme and sign-out), a "Sharing with you" strip of the friends whose
  location you can see, A→B routing with alternatives/steps (drive; walk/bike
  when self-hosted), saved/recent places per account, and four tabs: Map,
  People (friends, their locations, one-tap GPS sharing and who can see you),
  Today and Chats.
- **Identity & privacy** — every account has a generated public handle
  (`calm-otter-42`); friends add by exact username, pending requests show
  handles only, and real names/emails are revealed to accepted friends.
- **Admin console** — role-gated modules: overview, all accounts (including
  anonymous and never-signed-in), role/active changes, safe purge, PII-free
  diagnostics with triage, and an append-only audit trail. The compose stack
  runs auth, users, locations, messages and map services behind a gateway;
  diagnostics and the admin API sit behind the same gateway, at
  `/api/v1/diagnostics/` and `/api/v1/admin/`.
- **Desktop client** — map, Nominatim search, OSRM routing (drive/walk/bike),
  Overpass POIs, bookmarks, check-ins, emergency, offline tile packs.
- **Android client** - same Rust core packaged with Gradle + cargo-apk; responsive
  map-first shell, live OSM tiles via the backend, kiosk check-in, admin and
  tool screens, share-in via a small Java `onNewIntent` bridge, optional
  biometric unlock and a user-started foreground location service. Local crash
  reports, a rolling log and About → Troubleshooting make failures reportable
  without a server.
  Builds and runs on the API 37 x86_64 emulator; tag-driven signed arm64/armv7
  APKs come from the release workflow, and a physical AArch64 device run is
  still pending.
- **Consent model** — directional, precision-scoped (`exact` / `approximate` /
  `city_only`), with an optional label and expiry, pausable and revocable; enforced
  server-side.
- **Privacy** — no trackers and no analytics; no raw IP storage; no IP or WebRTC
  geolocation; local-only web assets (no Google Fonts or CDNs); ODbL attribution
  everywhere. Requests to outside services happen only when you use a feature
  that needs one: map tiles and the opt-in Streets and Satellite basemaps, place
  search and routing (public providers unless you self-host them), and a
  once-a-day release check that you can turn off in Profile & settings
  (ADR-0015). [`web/privacy.html`](web/privacy.html) lists each one.
- **Postgres persistence** - migrations 1-25, checked by hand against live Postgres 16 through 24 (25 is not yet run there)
  (the Postgres tests run only when `PINPOINT_TEST_PG_ADMIN_URL` is set, see
  [`docs/TESTING.md`](docs/TESTING.md)):
  a registered user and published location survived a server restart, and the
  split diagnostics/admin ports shared sessions, reports and audit rows.
- **OSM self-hosting** — `PINPOINT_TILE_URL`, `PINPOINT_NOMINATIM_URL`,
  `PINPOINT_OSRM_URL`, `PINPOINT_OVERPASS_URL`; public providers are demo
  fallbacks only.

**Still pending:** passkeys/magic links, an explicit provider-linking flow,
an iOS build, and physical AArch64
device validation. See the [roadmap](https://github.com/Prince-of-Nothing/Pinpoint/wiki/Roadmap) and
[`RELEASE_NOTES.md`](https://github.com/Prince-of-Nothing/Pinpoint/blob/Alpha/RELEASE_NOTES.md).

**Accessibility:** the native Android client cannot yet be used with TalkBack. The known
gaps and the planned order of fixes are in [`ACCESSIBILITY.md`](ACCESSIBILITY.md).

---

## Quick start

### Web (single binary)

```bash
cargo run --bin pinpoint-server
http://127.0.0.1:8000/  (in-memory store; register an account)
# → http://127.0.0.1:8000/status  (service + integration status, ADR-0016)
```

If port 8000 is taken (Docker), use `BIND_ADDR=127.0.0.1:8080`.

### Desktop

```bash
cargo run -- --backend http://127.0.0.1:8000
```

The shared MapLibre page (`web/map/`) can open in a separate native WebView
window from **Map → MapLibre map window → Open map window**. It is opt-in:

```bash
cargo run --features map-webview -- --backend http://127.0.0.1:8000
# or run the window directly (starts a loopback server on an ephemeral port)
cargo run --features map-webview -- --map-window
```

The window loads `http://127.0.0.1:<port>/map/index.html` from a Rust axum
server with HTTP Range support, so PMTiles works. WebView2 is required on
Windows, WebKitGTK on Linux and WKWebView on macOS. `wry`/`tao` need their own
event loop on the main thread, which eframe already owns, so the window runs in
a child process of the same binary. If the platform WebView runtime is missing,
the launcher opens the same loopback URL in the system browser and keeps the
server alive while Pinpoint runs. The egui map remains the fallback; auth,
friends and privacy behavior are unchanged. `web/` is resolved next to the
executable, from the current directory, or through `PINPOINT_WEB_ROOT`, so a
packaged build must ship the `web/` tree.

### Android (Rust APK)

```powershell
$env:ANDROID_HOME = "$env:LOCALAPPDATA\Android\Sdk"
$env:ANDROID_NDK_HOME = "$env:ANDROID_HOME\ndk\27.2.12479018"
$env:JAVA_HOME = "C:\Program Files\Eclipse Adoptium\jdk-21.0.13+9"
cd android
.\gradlew.bat :app:assembleDebug -Pabi=x86_64
adb install -r -d -t app\build\outputs\apk\debug\app-debug.apk
adb shell am start -n com.pinpoint.desktop/.PinpointActivity
```

The Android emulator reaches the host at `http://10.0.2.2:8080`; run
`BIND_ADDR=0.0.0.0:8080 cargo run --bin pinpoint-server`. Use Android Studio
for the emulator/logcat; Gradle packages the Rust `.so`, Java bridge and APK. See
[`android/README.md`](https://github.com/Prince-of-Nothing/Pinpoint/blob/Alpha/android/README.md) for prerequisites and caveats.

Pushing a `vX.Y.Z` tag that matches `Cargo.toml` runs
[`.github/workflows/release.yml`](https://github.com/Prince-of-Nothing/Pinpoint/blob/Alpha/.github/workflows/release.yml): it builds
one signed universal APK (`arm64-v8a` + `armeabi-v7a`), verifies the release
certificate and creates a draft GitHub release. Publish the draft so the in-app
About → Updates checker can see the notes and the direct APK link. Manual
workflow runs are dry runs. See [`android/README.md`](https://github.com/Prince-of-Nothing/Pinpoint/blob/Alpha/android/README.md) for
the key secrets and caveats.

### Docker

```bash
docker compose up --build -d
# gateway → http://127.0.0.1:8000/ (the web app)  · diagnostics /api/v1/diagnostics/ · admin API /api/v1/admin/ (local only)
# first boot: the `migrate` service creates the schema as the pinpoint_migrator role and
# exits; the services start after it. Then apply the least-privilege grants and the
# cross-domain foreign keys as superuser (an existing database: see docs/DEPLOYMENT.md):
docker exec -i pinpoint-db psql -U pinpoint -d pinpoint < db/02-grants.sql
docker exec -i pinpoint-db psql -U pinpoint -d pinpoint < db/init/03-fks.sql
# Alice/Bob as real headless clients:
docker compose --profile demo up -d alice bob
```

`pinpoint-demo-client` signs in through `/api/v1/auth/login` and publishes
locations through `/api/v1/locations/me`; it is not a server-side seed. The
internal gateway name is allowed to use plaintext HTTP only through the
explicit `PINPOINT_ALLOW_PLAINTEXT_HOSTS=gateway` opt-in (exact hostnames,
no wildcard); HTTPS remains the default everywhere else.

#### Docker disk maintenance

Rust builds accumulate BuildKit cache quickly (`docker system df`). Run an
Administrator PowerShell from the repository root to prune cache beyond 5 GB
and compact Docker Desktop's WSL disk:

```powershell
./scripts/docker-maintenance.ps1
```

The script keeps images, containers and volumes. Windows does not shrink
`docker_data.vhdx` automatically, so pruning alone does not return the space
to the host until the disk is compacted.

To stop build output filling the disk in the first place, run
`./scripts/clean-build.ps1`. It trims `target/` over 8 GB and removes idle
stray Pinpoint targets in the temp folder; add `-Docker` to prune the BuildKit
cache and dangling images too, and `-WhatIf` to preview. It never touches
volumes, databases or backups. `git config pinpoint.autoclean true` runs it
after every commit (`all` includes Docker).

### Release artifact

Unzip `pinpoint-desktop-windows.zip` and run `pinpoint-desktop.exe`. For the
web client, run `cargo run --bin pinpoint-server` (or the compose stack) and
open `http://127.0.0.1:8000/`, the server's default address.

---

## Architecture

One Rust crate (`pinpoint-desktop`): portable core in `src/lib.rs`, desktop
entry in `src/main.rs`, Axum API in `src/server/` (auth/users/locations/map
routers behind a gateway), OSM clients in `src/osm.rs`, platform code in
`src/platform.rs`. Desktop, Android, iOS and a WASM stub share the core.

- [`docs/ARCHITECTURE.md`](https://github.com/Prince-of-Nothing/Pinpoint/blob/Alpha/docs/ARCHITECTURE.md) - current module map
- [`docs/messaging.md`](https://github.com/Prince-of-Nothing/Pinpoint/blob/Alpha/docs/messaging.md) - E2E message protocol, limits and tests
- [`docs/adr/`](https://github.com/Prince-of-Nothing/Pinpoint/blob/Alpha/docs/adr/README.md) - the architecture decision records and their index
- [`docs/SECURITY.md`](https://github.com/Prince-of-Nothing/Pinpoint/blob/Alpha/docs/SECURITY.md) — security model and gaps
- [`docs/PRIVACY.md`](https://github.com/Prince-of-Nothing/Pinpoint/blob/Alpha/docs/PRIVACY.md) — GDPR posture
- [`docs/reference/api-contract.md`](https://github.com/Prince-of-Nothing/Pinpoint/blob/Alpha/docs/reference/api-contract.md) — live API
- [`docs/ARCHITECTURE.md`](https://github.com/Prince-of-Nothing/Pinpoint/blob/main/docs/ARCHITECTURE.md) - current module map
- [`docs/messaging.md`](https://github.com/Prince-of-Nothing/Pinpoint/blob/main/docs/messaging.md) - E2E message protocol, limits and tests
- [`docs/adr/`](https://github.com/Prince-of-Nothing/Pinpoint/blob/main/docs/adr/README.md) - the architecture decision records and their index
- [`docs/SECURITY.md`](https://github.com/Prince-of-Nothing/Pinpoint/blob/main/docs/SECURITY.md) — security model and gaps
- [`docs/PRIVACY.md`](https://github.com/Prince-of-Nothing/Pinpoint/blob/main/docs/PRIVACY.md) — GDPR posture
- [`docs/reference/api-contract.md`](https://github.com/Prince-of-Nothing/Pinpoint/blob/main/docs/reference/api-contract.md) — live API

---

## Quality gates

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo build --locked && cargo test --locked
```

CI adds `cargo-audit`, map QA, and the flagged release artifact job.

---

## License

MIT License; see [`LICENSE`](LICENSE). Map data © OpenStreetMap contributors, ODbL.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for the workflow and the pull request checklist,
and [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) for expected behaviour. Keep pull requests
small, and put docs in the same PR. Security changes need a regression test and a
fail-closed test. Commit subjects carry a type flag such as `[FIX] area: ...` (see
[COMMIT_RULES.md](COMMIT_RULES.md)). Commits are authored by the repository owner only,
with no co-author trailers. Report vulnerabilities privately as described in
[SECURITY.md](SECURITY.md).
