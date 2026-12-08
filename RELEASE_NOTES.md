# Pinpoint 4.0.0 - Release Notes

**Version:** `4.0.0` (from `3.1.1`) - **Status:** Major release for publishing. It hardens
accounts, sessions and friend requests, and it moves the sign-in and admin code to
checked, fail-closed paths.

**Database:** this release adds migrations 23 and 24. Run `pinpoint-migrate` with the
`pinpoint_migrator` role before the services start. A service refuses to start on a
schema that is behind.

**Highlights**
- An administrator's temporary password is flagged on the account until the person
  chooses their own. The desktop, Android and web apps say so, and the admin list shows it.
- Revoking a session removes its database row first. A revoked session stays revoked on
  the next reload. Sign-out, password change, session revoke and admin reset answer 503
  when the database refuses, instead of reporting success.
- Admin account changes, password resets and friend requests save before memory changes.
  A change that was not saved is not shown as done.
- A server panic no longer leaves a broken lock behind. Later requests keep working.
- The web client's `innerHTML` sites are reviewed and tested against unescaped input.
- Dependency fix: `serde_json` 1.0.157 (two RustSec advisories).

The full list is in the `4.0.0` section of [CHANGELOG.md](./CHANGELOG.md).

# Pinpoint 3.1.1 - Release Notes

**Version:** `3.1.1` (from `3.1.0`) - **Status:** Patch release. It fixes sign-in on
the hosted server and location on computers without GPS. It adds no database
migration (the latest is still 22) and needs no new configuration.

**Artifacts:** the same set as 3.1.0 under version 3.1.1. iOS reports
`CFBundleShortVersionString` 3.1.1 / build 30101.

## Fixed since 3.1.0

- **Sign-in on the hosted server.** When the browser still held a session cookie,
  sign-in, registration and anonymous recovery were refused with
  `403 Invalid CSRF token`, so people could not sign in and friend and location
  calls ran as an old session. These requests now start a new session as intended.
  Anonymous sign-in still refuses while a session is active.
- **Location on a computer.** A computer's first high-accuracy fix often took longer
  than the app waited, and Locate me and publishing gave up. A timed-out fix is now
  retried once with a coarse fix. The web cache is `pinpoint-offline-v13`, so
  installed web clients refresh their shell.

Walking and cycling routes still need `PINPOINT_OSRM_FOOT_URL` and
`PINPOINT_OSRM_BIKE_URL` on a server that offers them; driving works with the
default router.

---

# Pinpoint 3.1.0 - Release Notes

**Version:** `3.1.0` (from `3.0.0`) - **Status:** Minor release for the unified
desktop, mobile and web client. It includes everything in 3.0.1, which was merged
to `main` but never published on its own. It adds four database migrations
(19 to 22); read Compatibility before you deploy.

**Artifacts:** the signed universal Android APK (`pinpoint-android-3.1.0.apk`,
`arm64-v8a` + `armeabi-v7a`, minSdk 26, targetSdk 35), desktop and server zips
for Windows, Linux and macOS (`pinpoint-desktop-<os>-3.1.0.zip`,
`pinpoint-server-<os>-3.1.0.zip`), and `SHA256SUMS.txt` with the SHA-256 of every
file. Check a download with `sha256sum -c SHA256SUMS.txt` in the folder that holds
the files. Each platform publishes on its own: a platform whose build or download
check fails is left out of the draft, and the others still publish.

The server zips **are** the web bundle: the web client is embedded, so run
`pinpoint-server` (or `pinpoint-server.exe`) and open `http://127.0.0.1:8080/`.
iOS reports `CFBundleShortVersionString` 3.1.0 / build 30100. The APK keeps
`allowBackup=0`, `usesCleartextTraffic=0` and the network security config.

## What changed since 3.0.0

**Web**

- The emergency alert (SOS) is in the web app. The People screen has an
  Emergency alert card. The first tap asks for confirmation (it gives up after 15
  seconds or on Escape), then the alert is sent with your browser's location, or
  with coordinates you type when there is no fix. Alerts can be marked resolved
  and reopened.
- Two-factor set-up is in the account panel.
- Every account gets a generated username at sign-up. You can choose a unique one
  later: 3 to 24 letters, numbers and single hyphens.
- Changing your email needs your current password, your authenticator code when
  two-factor is on, and a code sent to the new address. Nothing changes until that
  code is entered.
- The default basemap is the Moldova copy kept on your own server, read from disk,
  so no tile request reaches the release host. The Docker stack serves it too.
- Four tabs (Map, People, Today, Chats), a "Sharing with you" strip, place search
  that falls back to data on the device, and Account → Server to switch servers
  after a confirmation. Only https is accepted, or plain http for this computer.

**Native (Android and desktop)**

- The map window and the Android WebView show real friends, search places, show
  and follow your location, and guide a started route from it. The desktop Locate
  button follows you every five seconds.
- Guidance names the next turn and its distance, moves on as you pass each one,
  recalculates when you leave the route, and says when you have arrived.

**Security**

- The session cookie is `Secure` for every host except loopback. A hosted server
  must use HTTPS (the `public` profile). Local development on `localhost` or
  `127.0.0.1` is unchanged.
- The idle session timeout defaults to 2 hours instead of 12. 30 minutes is the
  recommended setting for a public host.
- A photo note must be a real JPEG or PNG, and each account stores 200 photos and
  500 MB by default (`PHOTO_NOTE_MAX_COUNT`, `PHOTO_NOTE_MAX_MB`).
- The gateway rate limits API routes per client address at the edge, and the
  public `/registry` no longer lists internal hosts. `/api/v1/admin/` answers only
  from local networks, and every location sends `Strict-Transport-Security`.
- Postgres, diagnostics and the admin API no longer publish host ports.
  `docker-compose.dev-db.yml` opts native development back in, on loopback only.
- A taken email gets the same answer as any refused sign-up. Username lookups are
  throttled to 60 requests a minute per client.
- Auth limits are counted in Postgres, so replicas share one allowance. Every
  replica must use the same `DATA_ENCRYPTION_KEY`.
- A changed safety number shows as a warning beside the chat header, and sending
  waits until it is verified.
- The map page's scripts are files, and its CSP allows only same-origin scripts.
- Local message keys are namespaced by a server-issued account nonce.

**Included from 3.0.1**

- Android `pinpoint://publish` opens the map and no longer publishes your location
  on launch.
- The map server uses a random per-launch token, and refuses foreign origins and
  unexpected hosts.
- A private note is refused, not stored in plaintext, when its encryption fails.
- Chats shows an unread count, the dark palette matches the web client, and
  latitude and longitude are range-checked before a saved place is stored.
- The tag workflow writes `SHA256SUMS.txt` for every asset and attaches it to the
  draft release.

**Deployment and release**

- The Docker stack serves the web app through the gateway.
- `docker-compose.geo.yml` adds self-hosted Nominatim and OSRM; the runbook is
  `docs/SELF_HOSTED_GEO.md`.
- A tag builds every platform: Android AAB beside the APK, an unsigned iOS IPA, a
  Windows setup .exe, a macOS DMG (ad-hoc signed), and Linux `.deb` and AppImage.
  Signing still needs the credentials listed in `packaging/SIGNING.md`.
- `scripts/clean-build.ps1` keeps build output from filling the disk.

**Fixes**

- Migrations skip what already exists, leave owner-only statements to the table's
  owner, and take an advisory lock so services booting together do not race.
- Directions start from your own location, not the map centre, and a route to
  where you already are says so.
- A drag that ends over the map no longer opens the place under the pointer.

## Compatibility

- **Migrations 19 to 22 run when a service starts.** They add usernames, email
  changes, the account nonce and shared rate limits. Take a database backup before
  the first start.
- Email change stays off unless `PINPOINT_SMTP_*` is set (see `docker-compose.yml`).
- Hosted servers need HTTPS. Plain HTTP to a hosted name cannot keep a session.
- The web service worker cache is `pinpoint-offline-v12`, so installed web clients
  refresh their shell once.
- Cookies, sessions and encrypted message and note formats keep their earlier
  shapes. The API v1 contract tests in `tests/contract.rs` pass.

## Verification

- On a clean export of `Beta` at the release commit, `cargo fmt --all -- --check`,
  `cargo clippy --all-targets -- -D warnings`, `cargo build --locked` and
  `cargo test --locked` pass: **645 tests passed, 0 failed, 3 ignored**.
- Version fields agree: `Cargo.toml` and `Cargo.lock` say `3.1.0`; Android derives
  versionName `3.1.0` and versionCode `30100` from `Cargo.toml`; iOS reports
  `3.1.0` / `30100`; the service worker cache is `pinpoint-offline-v12`.
