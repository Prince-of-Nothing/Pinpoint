# Changelog

All notable changes to this project are documented here.
Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versioning follows
Semantic Versioning. 1.0.0 is the thesis demo release; production hardening is
tracked in the [wiki roadmap](https://github.com/Prince-of-Nothing/Pinpoint/wiki/Roadmap).

Release flags: `[FEATURE]` new capability · `[FIX]` bug fix ·
`[SECURITY]` hardening · `[DOCS]` documentation · `[INFRA]` build/deploy.
The per-item flagged list for this release is in
[`RELEASE_NOTES.md`](./RELEASE_NOTES.md).

## [Unreleased]

### Fixed
- [FIX] Server: an unknown path or a wrong method gets the same JSON error as every other failure (`not_found` or `method_not_allowed`), not an empty 404 or 405. The request ID is echoed on those answers too, on every service.
- [INFRA] Tests: the Markdown link check reads the files git tracks, so an untracked scratch folder in the checkout no longer fails the gate. The folder walk stays as the fallback without git.

### Security
- [SECURITY] Configuration: the server refuses to start, and names the variable, when `PINPOINT_SESSION_IDLE_MINUTES`, `PINPOINT_SESSION_MAX_DAYS`, `TRUST_PROXY` or `DATA_ENCRYPTION_KEY` is malformed. A bad value used to fall back to the default in silence, which could leave a longer session timeout in force.

## [4.0.0] - 2026-12-08

### Changed
- [INFRA] Server: Ctrl-C and SIGTERM stop the API services gracefully. Requests already in flight finish before the process exits, so a restart does not cut off a sign-in or a save.
- [FEATURE] Safety: the map has a persistent SOS control. It opens the Emergency alert card in People with its two-step confirm; nothing is sent from the map itself.
- [FEATURE] Safety: the recovery code is a blocking, centred dialog. Copy comes first, and "I saved it" stays off until the tick box confirms the code is stored.
- [FEATURE] Web: the empty map shows a welcome card. It says nothing is shared until you turn it on, and points to People and the map choice.
- [FEATURE] People: Live now is the first card in People. It lists the friends who share with you, with the precision of each share and how long it lasts. Friend locations now include the time a share ends, and it is null when the share has no end.
- [FEATURE] Web: the Chats tab shows unread messages as a count pill on its icon, and its name tells screen readers how many are unread.
- [FEATURE] Web: while the first-run map card offers the Moldova pack, the panel's offline banner waits, so there is one install prompt at a time. The locate, People, layers and account controls show a short name on hover and keyboard focus.
- [FEATURE] Web: on screens 981 px and wider the People, Today and Chats panel is a left column and the map follows it. Share my current location leads People on every width, the offline download moves to the end of the panel, and the sign-in form comes before the brand panel on wide screens.

### Fixed
- [FIX] Offline maps: the gateway sent `/map/map.js`, `/map/style.json` and `/map/fixtures/` to the map service, which does not serve them. The service worker precaches them, so it never installed and an offline download waited forever. Those paths now reach the web service.
- [SECURITY] Unfriend: removing a friend deletes the friendship and its location shares in one database transaction, and a failed removal says so instead of "Friend removed". A share row now follows its friendship through a foreign key (migration 23), so a reload cannot bring a removed share back (SEC-21).
- [FIX] SOS: the copy no longer says an alert turns on every share. It goes to the friends you share with, paused shares stay paused, and Pinpoint is not an emergency service.
- [SECURITY] Accounts: a new account gets a random handle, such as `calm-otter-4829173`, instead of one that counts up with its id. Existing handles do not change.
- [SECURITY] Deployment: the gateway no longer sends an `X-Upstream` header, which named the replica that served each request.
- [SECURITY] Server: every route has a 1 MiB body limit and a 30-second deadline, and a handler that panics returns a JSON 500 instead of dropping the connection. A request that is too large gets 413, and one that is too slow gets 408 with a JSON error. The combined server and each split service apply the same guards.
- [FIX] People: the panel's order is set in the markup, so Tab follows what is on screen: Live now, Share my location, Friends, then the rest. The offline download sits at the end of the panel.
- [FIX] Web: the SOS button keeps a readable label in dark theme.
- [FIX] Web: on phones the map's SOS button sits at the bottom left, so it no longer covers the zoom buttons on the right.
- [FIX] Web: keyboard focus on the map starts at the search field and the panel controls, before the map controls and attribution links.
- [FIX] Route: choosing Walk or Bike on a server with no router for that mode now says so in words and suggests Car, instead of showing the server's profile error. The service worker cache is `pinpoint-offline-v14`, so installed web clients refresh their shell.
- [FIX] People: the People tab shows how many friend requests wait for your answer, so an incoming request is visible without opening the list. An empty friend list now says how to start.

## [3.1.1] - 2026-12-02

### Fixed
- [FIX] Auth: sign-in, registration and anonymous recovery are no longer blocked by a session cookie the browser still holds. A stale cookie returned `403 CSRF_FAILED` on those requests, so signing in on the hosted server failed and friend and location calls ran as the old session.
- [FIX] Location: a computer's first high-accuracy fix often times out, and the app then gave up. A timed-out fix is now retried once with a coarse fix, so Locate me and publishing still get a position. The service worker cache is `pinpoint-offline-v13`, so installed web clients refresh their shell.

## [3.1.0] - 2026-12-02

This release also carries everything in [3.0.1] below. That version was merged to `main` but never tagged or published on its own.

### Security
- [SECURITY] Locations: a photo note must be a real JPEG or PNG. The payload is decoded and checked against the file signature, so arbitrary bytes are refused.
- [SECURITY] Sessions: the session cookie is `Secure` for every host except loopback. Plain HTTP to a hosted name cannot keep a session, so a hosted server must use HTTPS (the `public` profile). Local development on `localhost` or `127.0.0.1` is unchanged.
- [SECURITY] Compose: Postgres is no longer published on a host port by default. `docker-compose.dev-db.yml` opts native development back in, on loopback only.
- [SECURITY] Gateway: every location sends `Strict-Transport-Security`. nginx drops server-level `add_header` lines in a location that sets its own, so the HTTPS config never sent HSTS on proxied responses.
- [SECURITY] Compose: diagnostics and the admin API no longer publish host ports on 8005 and 8006. Both are reached through the gateway, and `tests/compose_ports.rs` fails if any service other than the gateway or Caddy publishes a port.
- [SECURITY] Messages: a changed safety number shows `Key changed` in the danger colour beside the chat header, not only inside the safety-number window.
- [SECURITY] Sessions: the idle timeout defaults to 2 hours instead of 12. `PINPOINT_SESSION_IDLE_MINUTES` still overrides it, and 30 minutes is the recommended setting for a public host.
- [SECURITY] Gateway: API routes are rate limited per client address at the edge (20 requests a second, bursts of 120), and the public `/registry` no longer lists internal service hosts and ports.
- [SECURITY] Sign-up: an email that already has an account gets the same answer as any other refused sign-up, so the response no longer confirms it is registered.
- [SECURITY] Lookup: `/api/v1/users/lookup` is throttled per client to 60 requests a minute.
- [SECURITY] Gateway: `/api/v1/admin/` answers only from the host and the Docker network; internet clients get 403.
- [SECURITY] Map page: its two scripts are now files (`theme-init.js`, `map-page.js`), and the page CSP allows only same-origin scripts (`script-src 'self'`), so injected inline script does not run. Inline styles stay allowed, because MapLibre sets them at runtime.

### Changed
- [FIX] Server: the per-request `CONVERGE` lines moved from stderr to debug level. Set `RUST_LOG=pinpoint=debug` to see them.
- [FIX] Web: the service worker cache is `pinpoint-offline-v12`, so installed web clients refresh their shell once.

### Fixed
- [FIX] Auth: login, registration and the other per-client auth limits are counted in Postgres, so two auth replicas share one allowance instead of each granting the full limit; without a database the counter stays per process. The bucket key is derived from `DATA_ENCRYPTION_KEY`, so every replica must use the same value.
- [FIX] Messages: native and web namespace their local message identity and peer cache by a server-issued account nonce, so a reset database that reuses a user id cannot hand one account's key to another. Account deletion also clears identities stored under the old id-only key.
- [FIX] Gateway: unknown `/api/` paths are rate limited at the edge like every other API route.
- [FIX] Compose: the Docker stack now serves the web app. A `web` service runs the embedded web client (no database, no secrets) and the gateway sends it every non-API path, so `http://127.0.0.1:8000/` opens the app instead of a JSON banner; unknown `/api/` paths answer 404 at the gateway. Applies to the HTTP and HTTPS gateway configs.
- [FIX] Database: migrations no longer fail with "must be owner of table" on every boot. Postgres checks table ownership for `CREATE INDEX` and `ALTER TABLE` before it looks at `IF NOT EXISTS`, so a service whose role did not create a table failed migrations 16 to 18 even though the objects were there. The runner now skips what already exists, leaves a statement it may not run for the table's owner to finish, keeps every other statement going, and takes an advisory lock so services booting together stop racing on the same table.
- [FIX] Scripts: `scripts/e2e.ps1` uses the session cookie and CSRF header like the web client, SHA-1 TOTP like the server, and its own fictional accounts, which it removes afterwards.
- [FIX] HTTPS profile: the plain-HTTP redirect keeps the public HTTPS port (`PINPOINT_HTTPS_PORT`, default 443), so a gateway mapped to another port redirects to a port that answers.
- [FIX] Accounts: an anonymous account is written to Postgres before its session exists, so a session never points at an account the database does not hold. A recovery code now works once, even across replicas.
- [FIX] Map: the "Choose a map" prompt is a compact strip, so it no longer covers the map, the location dot or friends' pins; it can be dismissed with "Not now".
- [FIX] Directions start from your own location when it is known, not the map centre, so a route no longer comes out 0 m long; a route to where you already are says so.
- [FIX] Map: a drag that ends over the map no longer opens the place under the pointer.
- [FIX] Map: the popup style is applied through a constructable stylesheet, so the strict `style-src 'self'` policy no longer blocks it.

## [3.0.1] - 2026-11-27
### Security
- [SECURITY] Android: `pinpoint://publish` (and its aliases) opens the map and no longer publishes your location on launch, so another app cannot publish it without a tap.
- [SECURITY] Map server: the map page gets a random per-launch token in its URL fragment, and the loopback server refuses requests with a foreign `Origin` or an unexpected `Host`, and any state-changing request without the token. A web page or another local process can no longer start offline downloads or deletes.
- [SECURITY] Database grants: the diag, locations and messages roles read only the non-credential columns of `pinpoint_users`, and the grants file now includes the place-note table the locations and users roles need. Existing deployments re-run `db/02-grants.sql`, which revokes the old table-level grant.
- [SECURITY] Private notes: a note is refused with an error instead of being saved in plaintext when its encryption fails.

### Changed
- [DOCS] Security docs now match the code: Argon2id with PBKDF2 re-hash, migrations 1-18, TOTP MFA and message E2E implemented, GitHub OAuth listed as working, and `AGENTS.md` names crate version 3.0.0.
- [FEATURE] Native phone map: all nine category chips show under the search, wrapping onto more rows instead of scrolling sideways.
- [FEATURE] Native theme: floating surfaces and cards take their shadow from the theme. The dark theme keeps the shadow it has; a light theme gets the web's soft green-black tint instead of a black one.
- [FEATURE] Native phone map: the zoom, locate, style, route and drawer controls move to the bottom right, as on the web, and stack above the "Sharing with you" strip; they step aside while a sheet is open.
- [FEATURE] Native messages: the empty states sit on a card, and received bubbles get a soft shadow and a hairline border; bubbles have rounder corners and roomier padding, while your own bubbles stay flat.
- [FEATURE] Native phone map: floating search, map controls, category chips, sharing strip and tab bar share one near-solid panel surface with a soft shadow; the controls are one card with hairline dividers and a fading hover; chips sit 12 pt under the search pill and the account avatar is centred on it.
- [FEATURE] Native cards (Friends, Today and the other card screens): a soft shadow lifts each card off the page, as part of the premium direction.
- [FEATURE] Native chat thread: the safety number moves behind an "i" button that opens a window with the number, its status and "Mark as verified", so the thread keeps its room. The Verified or Changed word stays beside the button.
- [FEATURE] Native friends and map: each accepted friend shows what they share and how old it is ("Exact · live now", "City only · 2 h ago", or "Not sharing location with you"), and stale or dead pins are dimmed so an old position never looks current.
- [FEATURE] Native phone map: remove the header row, place the account avatar (or Sign in) beside the floating search pill, use a magnifier search button, and move Sign out into the More menu. Other screens keep their header.
- [FEATURE] Native phone tab bar: a floating rounded pill with a line icon and label on each tab, as on the web. Labels stay 14 pt and tap targets 48 pt.
- [FEATURE] Native phone map: the floating zoom, locate, style, route and menu controls use painted line icons instead of letters and symbols. The actions are unchanged.
- [FEATURE] Native phone shell: four bottom tabs (Map, People, Today, Chats) with 14 pt labels and 48 pt targets, matching the web. People holds Friends and Sharing behind a switch, so Sharing moves off the bottom bar; Account opens from the avatar in the header, and the menu no longer repeats Messages.
- [FEATURE] Web navigation: four tabs instead of six: Map, People (friends, their locations, Share my location and Who can see me on one screen, people first), Today and Chats. Account moves to the avatar menu, and a forced password change now opens the Account screen instead of only highlighting a tab.
- [FEATURE] Web "Sharing with you" strip: the map shows everyone whose location you can see as avatars at the bottom-left, freshest first, with a Sunflower ring when updated in the last 15 minutes and a compact age ("now", "5 min", "3 h"); tapping one flies to them, a ring pulses once when that friend moves (off with reduced motion), and on phones the strip makes way for the drawer, sheets and the measure tool.
- [FEATURE] Web command bar: signed in, the header disappears and the map gets one bar at the top: the Pinpoint mark inside search, locate, panels, layers and an avatar menu with your @handle, Account and privacy, the theme switch and Sign out (closes on Escape or an outside click without also closing the drawer). The desktop column runs full height, dropdowns open right under the bar, and phones drop the duplicate panels button so the search field stays readable.
- [FEATURE] Web visual identity: the cream/serif/clay palette and all-caps eyebrow labels are replaced by Chișinău limestone surfaces, Codri-green ink and buttons, and one live colour (Sunflower) reserved for "shared right now", with a forest-night dark theme; headings use a heavy sans, controls are pills and sheets share one 14 px radius, labels stay in sentence case, and the sign-in screen gets a deep-green brand panel. Share and location statuses read as sentences ("Weekend: sharing your exact location until 27 Nov, 01:40") instead of dot-joined fields.
- [FEATURE] Web people lists: friends, friend locations and "Who can see me" rows show an initials avatar, the friend's name over a one-line status ("Wants to be friends", "Sharing location · updated 5m ago", "Weekend · Sharing · Exact · expires …") and one or two actions, with the rest in a "⋯" menu; incoming requests sort first and are highlighted, friend locations get "Show on map" instead of raw coordinates, and a sent request clears the username field. "Publish my location" becomes "Share my location": one GPS button that sends the real fix and accuracy, with manual coordinates folded under "Enter coordinates instead".
- [DOCS] Evidence: committed a desktop About capture showing the map-shortcut card; screenshot mode accepts `PINPOINT_SCREENSHOT_SCREEN=about`.
- [SECURITY] Crypto: random keys, salts and nonces are generated straight into typed arrays (`Rng::gen`) and fixed-size keys/nonces are read with checked `try_from` instead of zero-filled buffers plus `fill_bytes`/`copy_from_slice`; the login-timing dummy hash now hashes a random throwaway secret. Same RNG sources and behaviour, and the CodeQL `rust/hard-coded-cryptographic-value` false positives on these lines go away.
- [DOCS] Native: the About screen lists the map shortcuts (`+ / =`, `-`, `0`, `F`), generated from the same table that drives the key handler.
- [INFRA] Native: map shortcut gating (no modal/sheet open, no text field focused) is a pure helper with a four-case truth-table test.
- [DOCS] Evidence: live Chromium captures of the web drawer at 1280×720 (right column) and 700×720 (bottom sheet) are committed under `docs/assets` and linked from the evidence index.
- [DOCS] Evidence: committed the native drawer captures (1200 px side panel, 900 px overlay, 700 px bottom sheet) under `docs/assets` and linked them from the evidence index.
- [FIX] Web: on narrow windows and phones the search bar now sits under the header (as on desktop) with results, category chips and the layers menu opening below it, instead of floating above the tab bar over the attribution; the header shows only the @handle, keeping the account email on the Account screen.
- [DOCS] Release evidence: v3.0.0's Linux/macOS bundles are recorded as launch-tested (Xvfb screenshot, `Pinpoint.app` opened) and were re-uploaded from the passing dry run.

### Fixed
- [FIX] Native emergency: sending an alert now needs a second tap to confirm, so one accidental tap no longer notifies every friend.
- [FIX] Native phone map: restore the category chip list that a merge dropped, so `main` compiles again, and put the map button doc back on its function.
- [FIX] Deploy: the gateway publishes only on 127.0.0.1, public HTTPS is an opt-in `caddy` profile (`docker compose --profile public up -d`, set `PINPOINT_DOMAIN`), and the gateway trusts forwarding headers only from that proxy, so cookies get `Secure` and rate limits key on real visitors.
- [FIX] Friends: requests are sent by username only. The server no longer accepts an email address as a friend key, and an accepted friend's card shows the real name and handle, never the email.
- [SECURITY] Deployment: Postgres and role passwords are required from `.env` with no known defaults; Postgres, diagnostics and admin ports bind to loopback; `db-backup` writes encrypted `.dump.enc` dumps (AES-256-CBC, PBKDF2) that need `PINPOINT_BACKUP_PASSPHRASE`. Refs SEC-38.
- [SECURITY] Private notes: the server refuses to start with `DATABASE_URL` set and no `DATA_ENCRYPTION_KEY`, and existing plaintext place notes are encrypted at boot. Refs SEC-37.
- [SECURITY] Auth: wrong TOTP codes count toward the 15-minute lockout, and a correct password no longer resets the failure counter before the TOTP step.
- [SECURITY] Rate limits key on the socket address; `X-Forwarded-For` is honored only when `TRUST_PROXY=1`, which compose sets for the gateway-facing services.
- [SECURITY] Diagnostics: the sequence name is bound as a query parameter instead of being formatted into SQL.
- [FIX] Goal queue: a claimed prompt's deletion must land in its PR; `done` only clears the local claim and refuses while the prompt is still pending.
- [FIX] Build: `src/server/web_handlers.rs` and `tests/router_probe.rs` no longer fail to parse (a missing brace and a merged test body from #607), and the lat/lon range checks and two test-only lints pass `clippy -D warnings` on current stable, so CI builds again.
- [FIX] Native share: test the SaveShare payload fields; Save and Stop build the same request from the sheet.
- [FIX] Native navigation: the turn-by-turn banner advances through route maneuvers instead of reusing the stop counter, and OSRM maneuver coordinates are carried into the route steps.
- [FIX] Android: `scripts/android-smoke.ps1` waits for a focused, non-blank rendered screen and fails on ANR, instead of passing a black or hung app.
- [FIX] Android: device smoke waits up to 30 s for the app process on cold starts instead of failing at 10 s.
- [FIX] Native: the publish sheet's latitude/longitude fields use stable ids, so focus and IME state survive layout changes; a focus test covers both ids. An API 37 arm64 emulator run launched the app, signed in anonymously and opened the publish sheet.
- [FIX] Native: keyboard focus stays inside the open sheet; Tab reaches the share close control and wraps instead of sticking on the invisible input gate or the last button, and the share close is registered for focus.
- [FIX] Native desktop: selecting a search result no longer blocks map interaction or shortcuts; only visible sheets gate the map, since place/publish sheets are compact-only.
- [FIX] Web friends: restored the person rows after the #543 merge left the old requester → receiver loop in place; Sharing settings now lives in the row menu and closes the narrow drawer first.
- [FIX] Web map: opening or closing the drawer (or anything else that re-adds the location, trail, measure or route layers) while a basemap switch is still loading no longer throws "Style is not done loading" and shows the crash banner; those calls wait for the new style, and a basemap switch now redraws an active route instead of dropping it.
- [FIX] Web: Escape now stops at the top surface; a closed drawer no longer also hides the place sheet and steals focus from the toggle.
- [FIX] Web: opening a share sheet from the narrow drawer now closes the drawer first, so the sheet is not left outside the drawer's focus trap.
- [FIX] Web search: pressing Enter now cancels the pending autocomplete run, so a late rebuild cannot replace the results under a keyboard user.
- [FIX] Tests: the `app_lock` lockout-remaining test sets its deadline after the Argon2 hash and also checks an expired deadline, so slow CI hashing no longer flakes it.
- [FIX] Web: removed the duplicate ungated `/` listener in `nav.js`; search focus now respects modifiers, text fields and open drawers/sheets, and the input advertises the shortcut via `title` and `aria-keyshortcuts`.
- [FIX] Web search: a failed request (offline, server unreachable, rate-limited) now shows its reason and a Retry button in the results panel instead of "No places found near here"; searches show "Searching…", empty answers name the query, and an installed offline index says it searched the offline map.
- [FIX] Native: the "More" drawer overlays the map below 1100 px instead of reserving 380 pt, fixing the squeezed map/details columns at 820–1100 px. The side panel still reserves space above the breakpoint.
- [FIX] Web desktop: with the right-hand column open, the "Choose a map" card, the navigation banner and the status toast centre on the visible map instead of running under the column, and the navigation banner sits below the top search bar instead of covering it.
- [FIX] Native desktop: the drawer's Publish shortcut now opens the Map screen instead of setting the mobile-only publish-sheet flag, which did nothing on wide windows.
- [FIX] Web: the privacy page now names the current 3.0.0 release instead of 2.6.1; `scripts/check-release.ps1` fails if the version drifts again.
- [FIX] Release: rebuilt the v3.0.0 Windows server ZIP from current `main`, so its embedded web client serves `/privacy` with `3.0.0`; asset is now 5,179,113 B.
- [FIX] Native phone: Sign out is no longer in every header. It sits in the More menu behind the avatar, in the danger colour, away from the tiles.
- [FIX] Native phone: screens other than the map keep a 16 pt side margin, so headings and cards share one left edge instead of touching the screen edge.
- [FIX] Native emergency: the Send emergency alert label is dark ink on the danger colour, so it passes contrast (about 6.8:1, was about 2.5:1 with white text).
### Removed
- [INFRA] Config: `.env.example` no longer lists `SECRET_KEY` and `JWT_SECRET`. Nothing read them, so setting them did nothing.
- [FIX] Location: removed the client-side location encryption that produced a ciphertext nothing read (`src/security/e2e.rs`, `last_e2e_location_ciphertext`). Locations are sent to the server as before, and the docs now say they are not end-to-end encrypted.

## [3.0.0] - 2026-11-25
### Changed
- [DOCS] Release: v3.0.0 now publishes the signed universal `pinpoint-android-3.0.0.apk` (`arm64-v8a` + `armeabi-v7a`, 14,005,317 B); the evidence and deployment pages point at it and the duplicate debug release is gone.
- [DOCS] Version audit: the evidence index and deployment guide now name the 3.0.0 crate and `Pinpoint-mobile-3.0.0-debug.apk` (30000); the Midterm 2 package is explicitly marked as the v2.6.1 snapshot.
- [RELEASE] Pinpoint 3.0.0 unifies the desktop, Android/iOS and web version on the same Rust crate. API v1, the PostgreSQL schema, cookies and encrypted message/note formats are unchanged, so there is no data migration.
- [INFRA] The web service worker cache is bumped to `pinpoint-offline-v10` so installed clients refresh their precached shell on this major release.

## [2.7.1] - 2026-11-25
### Fixed
- [FIX] Native screenshot mode (`--screenshot`) now captures the real egui window with a seeded map screen and demo pins, instead of writing a gradient placeholder; a backend without readback support exits cleanly after a bounded wait.
- [FIX] Native map: friend labels now sit in a dark pill so they stay readable on light tiles; the desktop map opens the route panel for map actions and uses the window height, and screenshot mode can use the local backend for real tiles (plus `PINPOINT_SCREENSHOT_ROUTE=1` for a seeded route).

## [2.7.0] - 2026-11-25
### Changed
- [DOCS] API contract: a new "Response headers and throttling" section records the baseline headers, the `no-store` rule for API and map-query answers, the tile cache header and the `429` + `Retry-After` behavior.
- [DOCS] Evidence: a single index now links the gate, live smoke, SAST/DAST reports, backup self-tests, threat model, control register, traceability, models and artifact details for the report.
- [DOCS] Reference: the technology-stack, design-pattern and domain-data pages now describe the Rust system (crates, `src/patterns/`, real tables) instead of the removed Flutter/FastAPI design.
- [DOCS] Evidence: the security control register and requirements traceability matrix now describe the as-built Rust system (SC-01..SC-09, REQ-01..REQ-09) with current tests, scans and limitations instead of the removed Python backend.
- [INFRA] Backups: a host-side wrapper encrypts `pg_dump` with AES-256-CBC/PBKDF2 (openssl), verifies a decrypt roundtrip before deleting the plaintext temp file, and ships a restore script with a header check and overwrite guard; the passphrase stays outside the repository.
- [INFRA] DAST: a weekly ZAP baseline workflow starts the in-memory server and scans it, uploading the HTML/JSON report as an artifact; the latest report is committed under `docs/evidence/`.
- [INFRA] CI now runs CodeQL (Rust) as a SAST gate and Dependabot keeps Cargo and GitHub Actions dependencies current, complementing the existing `cargo audit` allowlist.
- [DOCS] Security architecture: the threat model is now STRIDE-tagged and scored (impact × likelihood) with a prioritised table, trust boundaries and an attack tree for location disclosure; the weeks 7–15 roadmap page the ADRs link to now exists with the as-built evidence index and open decisions.
- [INFRA] Native password forms now share pure, testable validators for registration and password change, covering 4-emoji rejection, 8-emoji acceptance, a missing current password, forced rotation and confirmation mismatch; the security-architecture test evidence matches the 373-test suite.
- [FEATURE] Tooling: `scripts/smoke.ps1` drives real sessions against a running server and checks the auth input rules, friendship rejection, location accuracy, share labels, notes, check-ins and the search bound (29 checks; exit code = failures).
- [DOCS] The testing guide now documents the Rust test layers, CI jobs and commands instead of the removed Go backend and its `thesis_content.md` reference.
- [DOCS] The threat-model attack tree now says a stolen phone exposes owner-only bookmark JSON, matching the code, instead of claiming AES-GCM bookmarks at rest.
- [INFRA] CI now runs the pure Node web UI checks (sharing consent and admin form wiring), so client regressions are gated like the Rust suite.
- [DOCS] The as-built API contract now matches the shipped routes: admin-only user endpoints, `receiver_username`, share labels/expiry/precision, history/notes/check-in fields, the FOSSGIS-only tile fallback and the real session lifetime.
- [DOCS] The authentication page now says the recovery code is stored as a SHA-256 hash, clarifies the admin audit table, and describes the admin-issued temporary password instead of "no password reset".
- [DOCS] Troubleshooting, threat-model, incident-response, domain-model and control-register pages now describe the owner-only 7-day trail and session revocation instead of "no history" and `SECRET_KEY` rotation.
- [DOCS] Authentication docs now record the shipped anonymous/recovery, admin password reset, session management and per-client rate limits instead of marking them pending.
- [DOCS] The deployment guide now describes the Rust stack (single binary, PostgreSQL, Compose, production checklist, desktop/Android/iOS) instead of the archived Python/Go/Kotlin steps; the Docker instructions use `db/init/03-fks.sql`.
- [DOCS] README now points at the 2.6.1 release and the actual Windows CI artifact instead of the old 1.2.1 bundle name.
- [DOCS] The security architecture page now describes the Rust server, the per-client throttles, the PostgreSQL session authority and the owner-only trail instead of the archived Go backend and its env vars.
- [DOCS] The security status and checklist now reflect PostgreSQL persistence, the queryable admin audit table, the implemented auth throttles and the `__Host-` cookie.
- [DOCS] The reference share-expiry snippet now enforces the seven-day cap instead of 24 hours.
- [DOCS] The public privacy policy now states the 7-day trail is pruned hourly, lists encrypted messages, explains the keyed-HMAC abuse limits, and drops the stale 1.5.0 build label.
- [INFRA] The convergence middleware only reloads the store for `/api/` requests, so loading a page no longer runs a full database refresh for every static asset.
- [DOCS] Threat model now records the per-client auth/write throttles and the owner-only 7-day trail instead of "no rate limits" and "latest-only".
- [DOCS] The security header list in `docs/SECURITY.md` now matches the server: HSTS, nosniff, XFO, Referrer-Policy, Permissions-Policy, COOP, CORP, X-Permitted-Cross-Domain-Policies and the web CSP.
- [DOCS] Security and privacy design notes now describe the real controls: per-account login lockout instead of per-IP limits, and the owner-only 7-day trail instead of "no history".
- [INFRA] Dependency audit: `audit.toml` records nine unmaintained or unsound transitive advisories with no fixed upgrade as accepted risk, so `cargo audit` passes with no open vulnerability.
## [2.6.1] - 2026-11-18
## [2.6.0] - 2026-11-18
## [2.5.1] - 2026-11-17
### Fixed
- [FIX] Web: the anonymous recovery code panel now sits above the fixed map shell, so the code and “I saved it” are visible and clickable on desktop and mobile.
- [FIX] Map: the local router resolves the catalog layout `packs/<region>/<region>.graph.bin` after an install (and still accepts the legacy root file), so `/map/route` works on a default map server without `PINPOINT_ROUTER_GRAPH`.
- [FIX] Sharing: exact shares keep full coordinates; create/update/delete write shares directly to Postgres instead of a whole-store snapshot, so a stale replica cannot resurrect a paused or revoked share.
- [FIX] Privacy: check-ins and emergency alerts require authentication and are owner-scoped; exact shares and the private-location paths now have regression tests.

## [2.5.0] - 2026-11-17
## [2.4.0] - 2026-11-17
## [2.3.0] - 2026-11-17
## [2.2.0] - 2026-11-17
## [2.1.0] - 2026-11-17
## [2.0.1] - 2026-11-17
### Fixed
- [FIX] Registration: the user row is inserted into Postgres before the session is created, so a new account cannot exist only in a replica's memory and be dropped by a background refresh; a failed insert now returns an error instead of a false `201`.

## [2.0.0] - 2026-11-17
## [1.5.2] - 2026-11-16
### Fixed
- [SECURITY] Postgres account erasure: each cleanup statement now runs independently, so an append-only audit table without `DELETE` permission can no longer abort the transaction before the user row is removed. Audit entries are anonymised, sessions expired and reports detached when deletion is denied; a user row blocked by a foreign key is scrubbed and disabled.
- [FIX] Account deletion removes the legacy `pinpoint_state` JSONB rollback snapshot so a restart cannot restore an erased account.
- [FIX] Persistence no longer aborts when `pinpoint_user_id_seq` is missing; migrations 11/12 tolerate absent optional service roles and registration falls back to a direct insert.
- [FIX] Self-deletion no longer writes a new audit row after erasure.

## [1.5.1] - 2026-11-16
### Fixed
- [SECURITY] Locations: `/api/v1/locations/friends` now requires an accepted friendship and an active, non-expired share owned by the location owner. Removed the demo bypass that returned every latest location to any signed-in user.
- [FIX] Account deletion now deletes related shares, friendships, locations, check-ins, emergencies, diagnostics, sessions and audit rows in one transaction before the user row, so Postgres erasure actually completes.
- [FIX] Removed seeded demo accounts, the demo login hint and demo friend pins; docs now explain the real admin bootstrap.

## [1.5.0] - 2026-11-16
## [1.4.2] - 2026-11-16
### Fixed
- [FIX] Android: a newly installed app version now performs one launch update check before the 24h throttle applies, so an upgrade no longer hides the new release.

## [1.4.1] - 2026-11-16
## [1.4.0] - 2026-11-16
### Changed
- [DOCS] Moved 146 non-essential design, SDLC, UML, component, tutorial, project and thesis docs to the [GitHub wiki](https://github.com/Prince-of-Nothing/Pinpoint/wiki) as 150 structured pages. Build/setup/testing/deployment, ADR, security, privacy, OSM policy and API-contract docs remain in `docs/`; cross-links and Map QA were updated.

### Removed
- [INFRA] Removed the `archive/` tree (315 historical files) and its Docker/build ignore entries. The old Go/Python/Kotlin/web stacks remain available in git history and ADR-0007.

### Fixed
- [FIX] Auth: `POST /auth/password/change` now verifies the current password and rejects a missing or wrong value without revoking the session.
- [FIX] Web: anonymous sign-in ignores repeated clicks while a request is in flight (partial #49).

## [1.3.15] - 2026-11-16
### Fixed
- [FIX] Release builds are one universal APK containing both `arm64-v8a` and `armeabi-v7a` native libraries. This prevents 64-bit-only devices from accidentally installing the 32-bit asset and reporting a bad package.

## [1.3.14] - 2026-11-16
### Changed
- [INFRA] CI: every pull request now fails unless its body links an issue with `Closes`/`Fixes`/`Resolves`/`Refs #N`; the `skip-issue-link` label is the escape hatch for release/tooling PRs.
- [INFRA] Android APKs are packaged by a Gradle module under `android/` (Java bridge, DEX, service manifest, resources) while cargo-apk builds the Rust `.so`; release workflow zipaligns and signs the Gradle output. Requires JDK 21 for AGP 8.7 (ADR-0017).
- [DOCS] Tracker: every issue now has a native GitHub type, a `PREFIX-n` title ID, one `severity:*` and one `priority:*` label. Adds `docs/ISSUE_TAXONOMY.md`, `scripts/new-issue.ps1`, a task issue template, and prunes the redundant `feature`/`fix`/`docs`/`release`/`go` labels.

## [1.3.13] - 2026-11-15
### Fixed
- [FIX] Updates: launching an older build now checks GitHub at most once a day, shows a banner when a newer release exists, and links to it. The check can be disabled in Profile & settings; the manual About check remains. Adds `prefs.json` persistence (opt-out, dismissed tag, last check) and ADR-0015.

## [1.3.12] - 2026-11-15
### Changed
- [INFRA] Every pull request must link an issue with `Closes #N` or `Refs #N`; documented in AGENTS/CONTRIBUTING and the PR template. The enforcing workflow is tracked in #29 pending the `workflow` token scope.

### Fixed
- [FIX] GeoJSON import writes once at the end instead of rewriting `bookmarks.json` per feature.

## [1.3.11] - 2026-11-15
### Security
- [SECURITY] Unix diagnostics: crash-report and log directories are created `0700` and files `0600`, so panic details, backtrace paths and log tails are not readable by other local users. Covered by Unix CI tests.

### Changed
- [DOCS] Process: every change now goes through a feature branch and pull request; `main` is never committed or pushed directly. Documented in `AGENTS.md`, `CONTRIBUTING.md`, the PR template and the commit helper guard.

## [1.3.10] - 2026-11-15
### Security
- [SECURITY] `platform::open_url` now allowlists only `mailto:`, `tel:` and `geo:`. HTTP/HTTPS, `file:`, `content:`, `intent:`, `javascript:` and `pinpoint:` are rejected and cannot launch arbitrary OS handlers; whitespace/control characters are rejected.

### Fixed
- [FIX] Crash diagnostics count only `crash-*.txt` files, matching the pending-report logic.

## [1.3.9] - 2026-11-15
## [1.3.8] - 2026-11-15
### Fixed
- [SECURITY] PIN lock: the wrong-attempt count and lockout deadline are persisted in `lock.json`, so force-stopping the app no longer resets the retry delay. The remaining lockout is enforced at startup; a correct PIN clears the state; the lock screen repaints the countdown.
- [FIX] Lock state writes stay atomic and fail closed on a corrupt file; tests cover reload persistence, lockout expiry, failure accumulation and the startup deadline.

## [1.3.7] - 2026-11-15
## [1.3.6] - 2026-11-14
### Removed
- [FIX] Android: remove the `ACTION_SEND` text-share target. Repeat shares were silently ignored while Pinpoint was alive because Android delivers them to `onNewIntent`, which the Rust-only `NativeActivity` cannot observe. Share-out (places/kiosk), `pinpoint://` and `geo:` deep links remain. `launchMode` stays `singleTop`; `standard` caused android-activity lifecycle errors and elevated threads. See ADR-0014.

## [1.3.5] - 2026-11-14
### Fixed
- [FIX] GPS: the publish action re-checks the fix after the active request and reports success in the device log; verified on the API 37 emulator against a local backend (`POST /api/v1/locations/me`).
- [FIX] Android debug builds can opt into screenshots for UI automation via `files/allow_screenshots`; release builds ignore the marker and keep FLAG_SECURE.

## [1.3.4] - 2026-11-14
### Fixed
- [FIX] Android: JNI now targets the live `NativeActivity`, not the Application context, so FLAG_SECURE, launch deep links, runtime permission requests and the share sheet actually run. Shared `ACTION_SEND` text opens the linked location.
- [FIX] Share/deep links: a linked coordinate now survives the first map render (zoom is initialized), so the map actually opens at the shared place. Repeat shares while Pinpoint is already running remain a documented Rust-only limitation.
- [FIX] GPS: only fixes newer than 10 minutes and with accuracy ≤5 km are published; providers are tried gps → fused → network → passive and one failing provider no longer hides the rest.
- [FIX] Lock: an unreadable `lock.json` fails closed, PIN changes use an atomic temp-file write with fsync, and existing Unix lock files are tightened to 0600.
- [FIX] Share parser: accepts map URLs surrounded by prose/trailing punctuation and `destination=` links; shared text can only open locations/kiosks, never `pinpoint://admin`.
- [FIX] Pinch zoom no longer pans with the first finger and no longer builds a zoom backlog at the 2/18 limits.

## [1.3.3] - 2026-11-14
### Security
- [SECURITY] Android: FLAG_SECURE blocks screenshots and screen recording of location data.
- [SECURITY] A release with no configured backend disables session restore and sign-in instead of sending credentials or a persisted session to the shared loopback port.

### Fixed
- [FIX] Android: report and log copies use the system `ClipboardManager`, so the no-email fallback leaves the full report on the real clipboard.
- [FIX] Android: reserve a bottom inset so the edge-to-edge gesture bar does not cover the mobile tab bar.
- [FIX] Diagnostics: redact Authorization/Bearer headers, JSON values, suffixed tokens and quoted coordinates; mailto re-redacts before encoding.
- [FIX] Logs: Clear log truncates the open writer, so subsequent events remain visible.
- [FIX] Crash prompt is marked seen after Email or Close, so it does not repeat on every launch.

## [1.3.2] - 2026-11-14
### Fixed
- [FIX] Android release: a rejected default backend URL now opens the app with the loopback offline fallback and a visible Offline badge instead of panicking before the UI.
- [FIX] Updates: opening About no longer contacts GitHub automatically; the release check runs only when the user presses Check for updates.
- [FIX] WASM: keep the web stub compiling by stubbing the native URL opener.

## [1.3.1] - 2026-11-14
### Fixed
- [FIX] Android: align the arm64 native library to 16 KB so the APK loads on Android 15+ devices configured with 16 KB pages.

## [1.3.0] - 2026-11-14
### Changed
- [INFRA] Repository cleanup: untrack the archived MSVC/Windows SDK, downloaded installers, Go toolchain and `archive/app/target`; `.gitignore` now covers them plus Android signing material.

### Fixed
- [FIX] Auth: native login accepts an optional TOTP code, so MFA-enabled accounts can sign in instead of always receiving `MFA_REQUIRED`.
- [FIX] Admin navigation is hidden for residents and shown for `admin`/`administrator` only.
- [FIX] Mobile route sheet sits above the bottom tab bar and no longer clips its actions.
- [FIX] GitHub update check forces IPv4, matching the tile proxy, so it works on Android emulators with a broken IPv6 path.
- [FIX] CI: scope sqlx to Postgres-only (removing unused SQLite/MySQL advisories), refresh the lockfile to mio 1.2.5, and keep axum/sqlx/tokio out of the wasm stub build.
- [FIX] Tiles: force IPv4 for proxy/download requests and avoid the Docker gateway on 8000 by using `10.0.2.2:8080` for Android debug builds.

## [1.2.1] - 2026-11-14
### Security
- [SECURITY] **ZAP baseline hardening**: `Permissions-Policy`,
  `Cross-Origin-Embedder-Policy`, `Cross-Origin-Opener-Policy` and
  `Cross-Origin-Resource-Policy` are set on every web response. Re-scan is
  0 high / 0 medium / 0 low; raw evidence in
  `docs/evidence/zap-baseline.*` and the summary in
  `docs/evidence/zap-baseline-1.2.1.md`.
- [SECURITY] Static JS/CSS now use `Cache-Control: no-cache` (revalidate)
  while HTML keeps `no-store`.

### Fixed
- [FIX] OS-keychain tests skip cleanly when Windows returns
  `ERROR_NO_SUCH_LOGON_SESSION` (headless/sessionless runs) instead of
  failing the suite.

## [1.2.0] - 2026-11-13
### Fixed
- [FIX] **DB bootstrap on Windows checkouts**: `db/init/01-roles.sh` is forced
  to LF (`*.sh text eol=lf`), so the container entrypoint no longer fails with
  `set: illegal option -` on a fresh volume.
- [FIX] **Real timestamps on publish**: location updates, emergency alerts,
  check-ins and friend requests use the current UTC clock instead of the seed
  date; friends see a truthful `updated_at`.
- [FIX] Duplicate friend requests are rejected; unknown/pending profiles no
  longer leak email or legal names.

### Infrastructure
- [INFRA] **Postgres verified**: migrations 1–15 applied against live Postgres
  16; a new user and location survived a restart; 8005 ingestion and 8006
  triage shared sessions and the report/audit tables.
- [INFRA] New binaries: `pinpoint-diag`, `pinpoint-admin`,
  `pinpoint-demo-client`; compose adds diag/admin services, gateway routes and
  the `demo` profile.

## [1.1.0] - 2026-11-13
## [1.0.0] - 2026-11-13
### Changed
- [SECURITY] **Password hashing → Argon2id** (`src/security/password.rs`): new hashes are
  Argon2id PHC strings (`$argon2id$v=19$m=19456,t=2,p=1$…`, OWASP-aligned,
  memory-hard) via the `argon2` crate 0.6. Legacy `pbkdf2$…` hashes still
  verify and are transparently re-hashed to Argon2id on the next successful
  login (`needs_rehash`). `pbkdf2` remains only for legacy verification and
  E2E key derivation. Chosen over bcrypt (72-byte limit, recent
  RUSTSEC-2026-0199 DoS advisory).
- [INFRA] Rust desktop client: bumped `eframe` 0.30 → 0.32, moving the Linux
  accessibility stack off `quick-xml 0.30.0` (RUSTSEC-2026-0194,
  RUSTSEC-2026-0195, both high) to `0.41.0`; `cargo audit` now exits 0 with
  0 vulnerabilities (5 unmaintained warnings only)

## [Unreleased-redundancy]
## [0.3.0] - 2026-10-13
### Changed
- Mobile client decision: Flutter → **Kotlin (Android-first)** due to no macOS/iPhone
  development hardware; Android emulator covers the full test loop

## [0.2.0]
### Removed
- Entire legacy Python/FastAPI backend (refactor complete; no `.py` files remain)

## [0.1.0]
