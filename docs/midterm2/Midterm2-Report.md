# Pinpoint - Midterm 2 Report

**Project:** Pinpoint - privacy-first location sharing for trusted friends  
**Version:** 3.0.1  
**Date:** 2 December 2026  
**Author:** Pleșu Dinu  
**Demo system:** local, started with `scripts/demo.ps1` (http://127.0.0.1:8080); the Render deployment is suspended  
**Source:** https://github.com/Prince-of-Nothing/Pinpoint  
**Release:** https://github.com/Prince-of-Nothing/Pinpoint/releases/tag/v3.0.1

---

## Abstract

Pinpoint is a privacy-first location-sharing application for trusted friends.
Its defining rule is that **friendship is not consent**: a friendship grants no
location access until the owner creates an explicit, directional share with a
chosen precision and (optionally) an expiry. The server enforces every access
decision; the client is never trusted.

The project is implemented as one Rust core (API, desktop and Android clients)
plus a vanilla-ES-modules web client: three client surfaces. A Rust/Axum API
persists users, friendships, shares, the latest
location, a private 24-hour trail, private place notes, check-ins, emergencies
and diagnostics in PostgreSQL. Offline map packs are published from
`pinpoint-maps`; the Moldova pack ships in both clients, while Romania data is
published upstream; the native Maps panel lists Romania as available, while
the web catalog currently lists Moldova only. The web
client installs the Moldova pack into OPFS and searches it without a network;
the native map server routes on the installed graph.

At Midterm 2 the delivered system is **v3.0.1**, run locally and verified by the Rust build and test gate:
registration and sessions, friendships, consent-based sharing, pause/revoke,
exact/approximate/city-only precision, the private Today trail, private photo
notes, offline map/search, online search and routing, account deletion,
diagnostics, end-to-end encrypted chats, two-factor set-up in the web client,
and a signed Android APK. The in-memory demo script creates three fictional
accounts (Alice, Bob, Carol) that exist only until the server stops; nothing is
seeded in the repository.

The report covers the problem, the delivered scope, architecture, consent and
security model, data model, verification evidence, the demo, limitations and
the next steps. It is paired with a demo script and a slide deck in this
directory.

---

## 1. Problem and goals

Location sharing is useful for safety, but most products treat friendship as
permanent access. Three failures motivate Pinpoint:

1. **Friendship equals access.** Once two people are friends, one can watch the
   other indefinitely unless the other remembers to disable something.
2. **Stale data looks live.** A last-known dot is often shown without a clear
   freshness state, which is dangerous in an emergency.
3. **Control is incomplete.** Pausing, revoking, narrowing precision and
   understanding who can see you are buried or missing.

Goals:

- **Consent for every share.** A share is one-directional, explicit, and
  revocable; the owner chooses exact, approximate or city-only precision and an
  optional expiry.
- **Server-side enforcement.** Every read and write is authorized again on the
  server; a modified client cannot widen its access.
- **Honest state.** Expired, paused and revoked shares fail closed; check-ins
  and emergency alerts are owner-scoped.
- **Privacy by default.** No trackers, no third-party scripts, no IP
  geolocation, no real user data in tests, and map attribution is always
  visible.
- **Offline-first maps.** A country pack can be installed on-device, searched
  without a connection, and used for local routing on the native client.

## 2. Delivered scope (v3.0.1)

| Area | Delivered | Status |
|---|---|---|
| Identity | Email registration, login, optional TOTP, opaque sessions, sign-out, sign-out everywhere, password change, account deletion | Live |
| Friends | Request by exact handle, accept/reject, remove; handles are public, emails are not searchable by other residents | Live |
| Sharing consent | Explicit share sheet with named friend, precision, duration, a confirmation summary, and an active/paused/expired/revoked state | Live |
| Location | Publish manual or GPS coordinates; friend reads only through an active, unexpired, owner-created share | Live |
| Daily trail | A private 24-hour trail of the owner's published points, listed and drawn on the map; owner-only, pruned to 7 days on the next publish | Live |
| Private notes | Label + message + optional JPEG/PNG photo attached to a place; downscaled in the browser, server-enforced at about 675 KB decoded, owner-only | Live (web); text-only native |
| Map | OpenFreeMap online basemap, OSM search, OSRM driving directions, saved/recent places and routes | Live |
| Offline | Moldova native pack: 138.5 MB transfer / 204.0 MB installed; web OPFS pack: 220.3 MB (93.2 MB PMTiles + 6.8 MB search SQLite + 120.3 MB Valhalla); OPFS install, service-worker range serving, offline search. Romania is listed in the native Maps panel; the web catalog lists Moldova only | Live web; native map server |
| Account | Active sessions with revoke, display name, diagnostics report, delete account | Live |
| Admin | Role-gated overview, users, diagnostics triage and append-only audit | Implemented; demo needs DB promotion |
| Messages | End-to-end encrypted chats (ECIES envelopes); a changed safety number holds sending until it is verified | Web + native |
| Emergency | Emergency alert (SOS) card with confirm-first send, resolve and reopen | Web + native |
| Clients | Web (embedded in the server), desktop, Android APK (`arm64-v8a` + `armeabi-v7a`, minSdk 26), iOS unsigned IPA, native map server | v3.0.1 |

Since 2.6.1 both clients use four tabs (Map, People, Today, Chats), list friends with the age of what each shares and dim stale pins. The native client's Today tab shows the trail and text notes. Photos remain
web-only because the native build has no image picker/decoder; the note list
labels a photo attachment and points to the web client.

## 3. Architecture

```mermaid
flowchart TB
  subgraph Clients["Clients"]
    Web["Web app<br/>vanilla ES modules + MapLibre/PMTiles"]
    Native["Desktop / Android<br/>Rust + eframe/egui"]
    MapWin["Native map server<br/>/map/* + packs"]
  end

  API["Rust API<br/>Axum /api/v1<br/>session + CSRF + account lockout"]
  PG[("PostgreSQL<br/>users, sessions, friendships,<br/>shares, locations, history, notes,<br/>check-ins, emergencies, diagnostics")]
  Tiles["OpenFreeMap<br/>online basemap"]
  OSM["OSM services<br/>Nominatim / OSRM"]
  Packs["pinpoint-maps<br/>catalog + country packs"]

  Web -->|"HTTPS, HttpOnly cookie + X-CSRF-Token"| API
  Native -->|"same wire contract"| API
  Web -->|"tiles"| Tiles
  Web -->|"search / route"| OSM
  MapWin -->|"catalog + range requests"| Packs
  API --> PG
```

The API is a single Rust service (the binaries can also run split by service:
auth, users, locations, map, diagnostics, admin). PostgreSQL is authoritative;
the in-memory store is used by unit tests and local demo mode. HTML and static
responses are sent by handlers that apply the security headers, session
validation and CSP. JSON API responses currently do not carry the same header
set. During a request, handlers validate input, check authorization, and then
write the response.

### Request flow for a friend location read

```mermaid
sequenceDiagram
  participant A as Alice (owner)
  participant API as Pinpoint API
  participant DB as PostgreSQL
  participant B as Bob (friend)

  A->>API: POST /api/v1/locations/shares<br/>{friendship, exact, 1 hour}
  API->>DB: INSERT share (owner = Alice)
  API-->>A: 201 + active share
  B->>API: GET /api/v1/locations/friends
  API->>DB: accepted friendship + active shares + latest locations
  API-->>B: 200 only if the share is Alice's, active,<br/>unexpired and to_friend/mutual
  Note over API,B: A paused/revoked share, an expired share,<br/>or a missing friendship returns no location.
```

## 4. Consent and security model

**Directional.** A share belongs to one owner and one friendship. Alice sharing
with Bob never implies Bob shares with Alice; `from_friend` rows are hidden from
"Who can see me".

**Precision.** `exact`, `approximate` (0.01 degree) and `city_only` (0.1
degree). The precision is applied **on read** by the server, and an unknown
precision is rejected rather than falling through to exact.

**Expiry and pause.** `expires_at` is checked on every read; a paused share is
inactive. The UI preserves the original expiry when pausing and never rewrites
precision on a pause.

**Emergency behaviour.** Triggering an emergency alert publishes the caller's
latest location and records the alert; it leaves every share's pause state
unchanged. Deleted shares stay gone, and a paused share stays invisible.

**Ownership.** Only the owner can pause, resume, edit or delete a share. A
missing or foreign share returns the same not-found envelope.

**Private locations.** Check-ins and emergency alerts require authentication
and are owner-scoped; another user cannot list or delete them.

**Sessions.** Argon2id password hashes, opaque 256-bit server-side sessions,
`HttpOnly` + `SameSite=Lax` cookies with `Secure` on HTTPS, a CSRF token bound
to the session and echoed in `X-CSRF-Token` on every unsafe request. HSTS and
the baseline security headers are sent on API JSON as well as HTML/assets.
Logout, "sign out
everywhere" and password changes revoke the session in the database, but the
per-process session cache means another replica can accept a revoked session
until its idle timeout. Login locks an account after five failures. The build
has no `__Host-` prefix. Auth limits are counted per client address in
PostgreSQL, so replicas share one allowance, and the gateway rate limits API
routes (20 requests a second, bursts of 120). The idle timeout defaults to 2 hours.

**Data minimization.** The server stores the latest location plus a bounded
history (24 hours visible; 7 days retained) and private notes. It does not
store continuous background tracking. The friend list, account data and trail
are never sent to Nominatim/OSRM/Overpass; a search sends only the query, and a
route sends only the endpoints being routed (which can be a friend's pin the
user chose to route to).

**Transport.** HTTPS off loopback; plain HTTP is accepted for loopback
development or an explicitly allowlisted internal host (ADR-0006). App assets,
API calls and OSM proxies are same-origin, with a strict CSP,
`frame-ancestors 'none'`, no third-party scripts and no trackers. The opt-in
online basemap loads style and tiles from OpenFreeMap. The CSP
allows inline styles (MapLibre) and `wasm-unsafe-eval` (SQLite); those are
documented relaxations. The gateway sends Strict-Transport-Security on every location.

## 5. Data and persistence

Migration 16 adds `pinpoint_location_history` and `pinpoint_place_notes`.
Earlier migrations add users, sessions, friendships, shares, locations,
check-ins, emergencies, counters, the rollback snapshot, diagnostics and the
admin audit.

| Table | Purpose | Retention / access |
|---|---|---|
| `pinpoint_users` | Account, role, password hash, MFA fields | Until account deletion |
| `pinpoint_sessions` | Opaque session id, CSRF token, activity | Sliding idle expiry; revoked on logout |
| `pinpoint_friendships` | Requester/receiver/status | Until removed or account deletion |
| `pinpoint_shares` | Owner, friendship, direction, precision, expiry, active | Until revoked; expired rows fail closed |
| `pinpoint_locations` | Latest published location per user | Replaced on publish; deleted with account |
| `pinpoint_location_history` | Owner-only trail points | 7 days; 24 hours returned |
| `pinpoint_place_notes` | Private text/photo notes | Until the owner deletes them or the account |
| `pinpoint_checkins` / `pinpoint_emergencies` | Owner-scoped safety state | Owner-only; deleted with account |
| `pinpoint_diagnostic_reports` | User-initiated reports: numeric id + public handle, no email/IP/coordinates | Admin triage |
| `pinpoint_admin_audit` | Admin actions; append-only through the API, removed or anonymised on erasure | Read-only audit |

Direct writes are used for sessions, friendships, shares, the latest location,
the trail and notes. A whole-store snapshot still upserts users, check-ins and
emergencies, so a stale replica can revert a password, role or MFA change and
can resurrect a deleted check-in. This is a known multi-replica gap scheduled
before public use.

## 6. Verification and evidence

The project is verified at four levels.

### 6.1 Build and test gate

```
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo build --locked
cargo test --locked
```

Latest result: the 3.0.1 release gate passed with **572 tests passed, 0 failed,
3 ignored** (the ignored ones need a running server) [release notes]. On 2 December
2026 `cargo build --locked` and `cargo test --locked` were re-run on the working
tree: the build succeeded and every test binary reported `ok`, with 0 failures.
fmt and clippy were not re-run that day. The suite results below were recorded on
v2.6.1 and are kept as a snapshot of what each suite pins:

| Suite | Result | What it pins |
|---|---|---|
| `tests/location_consent.rs` | 10 passed | friendship is not consent; exact precision; pause/revoke owner-only; expiry; invalid values; owner-scoped check-ins/emergencies |
| `tests/today.rs` | 2 passed | owner-only trail; owner-only notes; validation; unauthorised rejection |
| `tests/contract.rs` | 11 passed | auth envelope, CSRF header on unsafe methods, numeric IDs, new history/notes paths |
| `tests/assets.rs` | 11 passed | same-origin assets, CSP, service-worker cache rule, new UI wiring |
| `tests/router_probe.rs` | 17 passed | route table, health, auth gates, admin gates |
| `tests/account_delete.rs` | 1 passed | confirmation + password + cascade |
| `tests/auth_password.rs` | 1 passed | current-password requirement |

### 6.2 Live API checks (recorded on v2.6.1)

A manual two-account live run on the then-deployed service (since suspended) checked these flows
(14 assertions):

- email registration and login;
- friend request and accept;
- publishing two exact points;
- the owner's 24-hour trail (exact coordinates), and the trail is empty for the
  other user;
- private note create/list/delete, owner-only, with another user receiving
  `400`;
- exact share visibility to the friend;
- pause hides the location, resume restores it, revoke removes it;
- unauthenticated check-ins/emergencies return `401`;
- account deletion invalidates the session and login.

Latest live run on **v2.6.1**: **14/14 functional checks** passed (two email
accounts; trail, notes, exact share, pause/resume/revoke and account deletion).
This was a manual run; its transcript is not archived in the repository. The
functional assertions all passed; the separate version-string assertion in the
old script still expected `2.6.0`, while the server correctly reports `2.6.1`.
An earlier demo-hardening run on v2.5.2 passed **24/24** checks (also
unarchived).

### 6.3 Browser checks (recorded on v2.6.1)

- Live web UI: **9/9** manual assertions (empty-map prompt, online map,
  two-point trail, trail toggle, photo preview, note save + map marker, mobile
  no horizontal overflow); transcript not archived.
- Offline web: **7/7** manual assertions (Moldova install, map and local
  search with the network off; the page is not reloaded); transcript not
  archived.
- Sharing UI unit checks: **17/17** (reproducible: `node web/app/test/sharing-ui.mjs`).

### 6.4 Artifact and demo checks

- Release `v3.0.1` (from the release notes): signed `pinpoint-android-3.0.1.apk`
  (`arm64-v8a` + `armeabi-v7a`, versionCode `30001`), desktop zips for Linux,
  macOS and Windows, server zips for the same three systems, and
  `SHA256SUMS.txt` covering every file. No migration was added since 3.0.0.
- Demo server: `scripts/demo.ps1` started `pinpoint-server` on 2 December 2026
  and `/health` returned `{"database":"not configured","mode":"in-memory",
  "status":"healthy","version":"3.0.1"}`. The script seeds Alice, Bob and
  Carol, with Alice friends with Bob and Carol.
- The public Render deployment returns "This service has been suspended by its
  owner", so no live-site claim is made for 3.0.1.

## 7. Demo and presentation

- **Demo script:** [`Demo-Script.md`](./Demo-Script.md) (written for 2.6.1 against
  the live site) and `data/demo/demo-script.md`, the click path of the local
  `scripts/demo.ps1` demo used for 3.0.1.
- **Presentation:** [`Presentation.md`](./Presentation.md) - 13-slide deck with
  speaker notes, timing and Q&A preparation.
- **Printable deck:** [`slides.html`](./slides.html) (open in a browser and
  print to PDF; A4 landscape).
- **Screenshots:** [`assets/`](https://github.com/Prince-of-Nothing/Pinpoint/releases/tag/v3.0.0) - login, map, Today, notes, mobile,
  native theme, offline pack, offline route.

The run is: start `scripts/demo.ps1`; sign in as Alice; Moldova map from the
local pack; search Bălți and route from Chișinău (search and routing need
internet); share with a friend; pause and revoke; Chats. The accounts are
fictional and live only in memory.

## 8. Requirements traceability

| Requirement | Evidence |
|---|---|
| Register, login, logout, session control | `tests/contract.rs`, `tests/auth_password.rs`, live UI |
| Friends by handle; accept/reject/remove | `tests/router_probe.rs`, live UI, `tests/location_consent.rs` |
| Friendship alone grants no location | `tests/location_consent.rs::friend_locations_require_an_active_share` |
| Explicit, directional share with precision and expiry | `src/server/locations_handlers.rs`, `tests/location_consent.rs`, live UI |
| Pause/resume/revoke; owner-only | `tests/location_consent.rs`, live 14/14 on v2.6.1 (historical) |
| Exact coordinates are not rounded | `tests/location_consent.rs::exact_share_keeps_full_precision` |
| Private 24-hour trail | `tests/today.rs`, `assets/03-today-card.png` |
| Private text/photo notes | `tests/today.rs`, `assets/04-note-card.png` |
| Map, search, route | live OpenFreeMap/Nominatim/OSRM, `assets/map-clean.png`, `assets/08-route.png` (native router) |
| Offline pack, map and search | `assets/07-offline.png` (native map page), offline 7/7 manual |
| Account deletion and session revocation | `tests/account_delete.rs`, live erasure |
| Diagnostics and admin gates | `tests/router_probe.rs`, `src/server/admin_handlers.rs` |
| Security headers, CSP, same-origin assets (HTML/assets; API JSON headers pending) | `tests/assets.rs`, `src/server/web_handlers.rs` |

## 9. Limitations and risks

- **Admin console needs DB access.** There is no seeded admin and no HTTP
  bootstrap. An existing account must be promoted with
  `pinpoint-admin --promote-email <email>` and `DATABASE_URL`; until then the
  Admin tab is hidden.
- **Public deployment is suspended.** The Render service is offline; the demo
  runs locally and the Moldova pack must be present in `dist\offline\moldova`
  (it is not at the time of writing, so the basemap pack is fetched with
  `scripts/fetch-moldova-pack.ps1`).
- **Email recovery is not built.** Two-factor set-up is in the web account
  panel; there is no email password reset, and email change needs SMTP
  configured.
- **Offline web directions are unavailable.** The web client always calls
  `/map/route`; the offline pack supports map + search. A cold offline reload
  lands on Sign in; map and local search work only in an already-loaded tab.
  The native map server routes on the installed graph.
- **Native photos are not implemented.** The web client supports photo notes;
  the native client sends text notes and labels attached photos.
- **No always-on tracking by default.** The trail records explicit publishes,
  not a 24/7 GPS trace. The Android client can optionally publish the latest
  location on a fixed interval, with a persistent notification and an off
  switch.
- **Anonymous accounts are not demo-safe on the multi-replica deployment.**
  Use email accounts.
- **Transport/cookie hardening is partial.** The session cookie is `Secure` on
  HTTPS and API JSON carries HSTS/nosniff/XFO/Referrer-Policy, but there is no
  `__Host-` prefix and no per-IP auth limit.
- **Key storage is planned, not done.** Moving the fallback keychain master
  key out of the app-data folder, and stopping the per-request database reload,
  are design plans only (`docs/security/keychain-master-key-plan.md`,
  `docs/performance/db-reload-plan.md`).
- **Session revocation is not instant on every replica.** The session cache is
  per process, so a replica that already cached a session can accept it after
  logout or a password change until its idle timeout expires.
- **Dependency audit.** Nine transitive crates are unmaintained or carry a
  soundness warning with no fixed upgrade; `audit.toml` records them as
  accepted risk. No known vulnerability is open.
- **Scale.** The service is a modular monolith with a per-request convergence
  refresh; it is sized for a demonstration and small trusted groups, not a
  global consumer workload.

## 10. Next steps

1. Promote and verify the admin console with the deployment database; add a
   documented bootstrap path that does not require direct SQL.
2. Account recovery by email.
3. Friend-visible notes with per-note consent, or explicit per-note sharing.
4. Offline web routing via a WASM router or a native bridge.
5. Mobile photo picker + image decoding.
6. Replace the per-request full refresh with targeted queries and a shared
   session/rate-limit cache; load-test the multi-replica path.
7. Replace or pin the nine advisory crates so `cargo audit` stays clean, and
   keep the CI jobs deterministic.
8. Add a background-location design with explicit consent, retention and a
   visible indicator before claiming a "daily tracer" beyond explicit
   publishes.
9. Replace emergency share reactivation with an explicit, time-boxed
   emergency visibility grant that restores the previous pause state.

---

## Appendix A - Primary endpoints

```
POST /api/v1/auth/register        POST /api/v1/auth/login
POST /api/v1/auth/logout          GET  /api/v1/auth/me
GET  /api/v1/auth/sessions        POST /api/v1/auth/logout-all
POST /api/v1/friendships/         GET  /api/v1/friendships/
POST /api/v1/friendships/:id/respond
POST /api/v1/locations/me         GET  /api/v1/locations/me
GET  /api/v1/locations/friends
GET  /api/v1/locations/history
GET/POST /api/v1/locations/notes  DELETE /api/v1/locations/notes/:id
GET/POST /api/v1/locations/shares PATCH/DELETE /api/v1/locations/shares/:id
GET/POST /api/v1/locations/check-ins
GET/POST /api/v1/locations/emergency
POST /api/v1/diagnostics/report
GET  /api/v1/admin/overview|users|diagnostics|audit
```

## Appendix B - Reproduce the gate

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo build --locked
cargo test --locked
```

Live health:

```bash
powershell -ExecutionPolicy Bypass -File scripts/demo.ps1 -NoBrowser
curl http://127.0.0.1:8080/health
# {"database":"not configured","mode":"in-memory","status":"healthy","version":"3.0.1"}
```

---

*Prepared for Midterm 2 (refreshed 2 December 2026 for v3.0.1). Screenshots in
`assets/` were captured on 2.6.1 and the web layout has since changed to four
tabs; the native captures are current to 3.0.0. Evidence marked v2.6.1 is
historical and was not re-run.*
