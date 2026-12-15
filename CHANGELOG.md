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

### Added
- [FEATURE] Desktop: the side menu is shorter. It lists Map, Today, Messages, People (Friends and Sharing on one screen with a switch), Emergency and Profile; Places, Saved, Trips, Password, Kiosk, Updates and Admin sit under "More", which opens by itself when you are on one of them.
- [FEATURE] Desktop and phone: the language list has a search box. Type part of a language's own name, its English name or its code; Enter picks the first match.
- [FEATURE] Every app keeps a free band round the window, 2.5% by default, and you can choose None, 2.5%, 5% or 10% under Profile and settings. In the browser it is never less than the notch and rounded-corner space the device reports; the Android and iOS apps keep a fixed strip at the top for the status bar (ADR-0035).
- [FEATURE] Six colour themes (Limestone, Forest night, Midnight, Sand, Ocean, High contrast), a font choice and four text sizes, on desktop and in the web client; the Android and iOS apps share the desktop code but were not built or run here. The desktop app carries its fonts (SIL Open Font License); the web client uses the fonts your device has.
- [FEATURE] Desktop: text screens keep a readable column on wide windows, cards have more room inside, and Profile opens with your avatar, name and @handle.
- [FIX] Desktop: the route panel was cut short after the edge band was added; phone forms (emergency and kiosk) no longer push their buttons off the screen.
- [SECURITY] Server: with the separate sign-in service running as its own database role, saving its changes to accounts was refused, so failed sign-in counts and similar changes never reached the database. Migration 28 and `db/02-grants.sql` give the role the one missing permission (UPDATE on the user id counter); run the migrate step before starting the new services.
- [SECURITY] Server: updated the email library to 0.11.26, which fixes four published advisories (SMTP command injection, path traversal in its file transport, a slow line-ending conversion and predictable MIME boundaries). A new test sends every private route a request with no session and expects it to be refused.
- [DOCS] Linux and FreeBSD: the server, desktop app and migration tool compile for FreeBSD. OpenBSD and NetBSD were not checked.
- [FIX] Server: check-ins and emergency alerts are saved the moment they are made, with ids from the database (migration 27, ADR-0034). Before, two replicas writing at once could overwrite each other's, a deleted check-in could come back, and an alert the database refused was still reported as sent.
- [FIX] Desktop: the sign-in screen names the server it will use, and `scripts/start.sh` opens your saved server instead of starting a demo one.
- [FEATURE] Desktop: you can show a planned route to chosen friends, who see the line, the destination and your arrival time on their map (ADR-0033). It is a switch for each friend under Sharing, off by default and only for exact shares, and it ends when you stop it or two hours after you were due. The web app does not show routes yet.
- [FIX] Desktop: "Use my location" in the route planner no longer fills in a fixed city when the position is unknown; it says so.
- [FEATURE] Desktop: the check-in and saved-place forms have "Use my pin" and "Pick on the map", and these and the emergency form have "Use my current position". Nothing is sent until you press the form's own button.
- [FIX] The apps no longer offer typed or clicked positions for sharing your location: it comes from GPS, or Wi-Fi on a computer without it. The emergency form keeps its typed fields so an alert can still be sent when neither works.
- [FEATURE] Linux desktop: without GPS, Pinpoint can find you from nearby Wi-Fi routers through beacondb.net. It is off until you press Allow, runs only when you ask where you are, and can be turned off in Profile and settings (ADR-0032). Friends see how rough an exact position is when it is off by more than 100 m.
- [FIX] Desktop: accepted friends are shown by nickname or name instead of a pair of usernames. The unused "Direction" choice is gone from Sharing, and "Find nearby" searches around the middle of the map instead of one fixed city.
- [FIX] Desktop: a computer that cannot find its position says so instead of offering to record a track. Option lists sit in rows, cards line up, and several screen titles and messages are in plainer words.
- [FEATURE] Desktop map: zoom is smooth and follows the pointer (wheel, touchpad, pinch and double click), cached tiles fill in while new ones load, and the zoom and locate controls float on the map.
- [FEATURE] Desktop: on a computer with no location source, the Locate button places your own pin by clicking the map. Nothing is sent.
- [FEATURE] Desktop: signed out, the map offers to load online map images. Nothing extra is fetched until you choose it.
- [FEATURE] Desktop: a side menu replaces the row of screen tabs, and the light theme is the default on native; dark stays available under Profile and settings. The map panel puts search first, then one button to share your location. Text fields are as tall as buttons, the sign-in and register forms are one centred column, and the map buttons wrap in a narrow window.
- [FEATURE] Linux and macOS: `scripts/start.sh`, or the `Start Pinpoint.desktop` shortcut on Linux, builds, starts a local in-memory server with three demo accounts and opens the desktop app.
- [FEATURE] Maps: a running offline download can be cancelled from the Maps panel. Files already installed are kept, and the file in progress is discarded.
- [FEATURE] UI: a light (limestone) theme on native, chosen under Profile and settings. Every screen reads its colours through the active palette, so the choice applies everywhere.
- [FEATURE] UI: the route and share sheets and the nav drawer share one frame (radius-lg, the surface, space-4 padding, a title row with a close control), and the web sheet and drawer share one base. The close control is now a round icon button, and Stop sharing and Sign out are danger buttons.
- [FEATURE] UI: one button system with five variants (primary, secondary, danger, ghost, icon), on the web and natively. Legacy web button classes share the variant styles, the focus ring is a 2 px accent ring, and the danger actions (emergency alert, delete account) use the danger fill.
- [FEATURE] Desktop: `pinpoint-desktop --version` (or `-V`) prints the version and exits; `--help` lists it.
- [INFRA] Server: `PINPOINT_DB_MAX_CONNECTIONS`, `PINPOINT_DB_ACQUIRE_TIMEOUT_SECS` and `PINPOINT_DB_STATEMENT_TIMEOUT_MS` set the database pool size, the wait for a free connection and a statement limit. The defaults are the old ones (10 connections, 5 seconds, no statement limit), and a malformed value stops the start.
- [INFRA] Tests: `tests/friendship_removal.rs` and `tests/session_lifecycle.rs` cover ending a friendship (the two people only, and a withdrawn request), and sign-in and logout (an unknown account and a wrong password get the same answer, logout ends one session, logout-all ends all). `tests/account_delete.rs` also checks that a deleted account leaves its friends' lists at once. They run on the in-memory store, so no Postgres is needed.
- [INFRA] Tests: `tests/csrf_routes.rs` sends every state-changing `/api/` route a write with a valid session and no CSRF token, and expects a refusal. The routes are read from the source, so a new write route is covered without an edit to the test. The route reader moved to `tests/support/routes.rs`, which the API reference test also uses.

### Changed
- [DOCS] Design: component specs for the button, surface, segmented control, tab bar, chip, field, badge and sheet, in design/components. Each spec names its variants, states, accessibility and tokens, and lists the known gaps the code has today.
- [INFRA] Design tokens: `design/tokens.json` is the one source for colours, scales, motion and shadows. `tools/design-tokens/generate.mjs` writes `web/app/tokens.css` and `src/ui/tokens.rs`, so the web and native palettes are generated rather than mirrored by hand.
- [INFRA] Lints: the QR code module no longer allows every clippy lint. Its three small style findings are fixed, and only the two index-loop lints remain, each with its reason. The unexplained allows elsewhere now carry a reason, and the unused `PgRepository::from_pool` is removed.
- [INFRA] Server: `auth_handlers.rs` is a module folder. `mfa.rs` holds TOTP, `password.rs` the password change and `anonymous.rs` the anonymous accounts and recovery; `mod.rs` keeps register, login, logout and sessions. Behaviour is unchanged. The architecture ratchet reads a module folder as one module, so its counts still cover all of it.
- [DOCS] Security and deployment: the hardening checklist in `docs/SECURITY.md` names the evidence for each ticked item and is the one list; `DEPLOYMENT.md` section 4 points to it and keeps the operator steps.
- [DOCS] Setup and troubleshooting: removed advice for things this repository does not have (the `WEBGPU_BACKEND` variable, `get_msvc.py`, the Podman and mock-API setups, and links to `USER_GUIDE.md` and `END_OF_SERVICE.md`). The lock-file advice no longer suggests `cargo update`. `SETUP.md` describes the desktop build and points Android and iOS to their own docs. The section numbers are fixed.
- [DOCS] Release: `DEPLOYMENT.md` has a release checklist. It names the version metadata check, the release workflow and its tagging rule, and the Postgres tests that are run by hand.
- [INFRA] Tests: `tests/changelog_flags.rs` fails when a bullet under `[Unreleased]` has no type flag.
- [INFRA] Server and mobile: the shutdown messages, the audit-write failure and the Android launch error go through the logging module instead of stderr. The Android error was printed twice.
- [INFRA] CI: the web-tests job runs every browser-free file in `web/app/test`. It used to be 23 hand-written steps plus a guard that failed on an unlisted file. A new test file now runs without an edit to `ci.yml`; `route-ui.mjs` and `search-ui.mjs` still need a browser and run nowhere yet.
- [DOCS] Testing and security: `docs/TESTING.md` lists the newer checks and says that no CI job runs the Postgres tests, which skip themselves without `PINPOINT_TEST_PG_ADMIN_URL`. The threat model's session timeout (F-13) and the deployment checklist now match the 30-minute compose default, and `DEPLOYMENT.md` says what a malformed setting does.
- [DOCS] README: the privacy bullet lists the outside requests the app makes (map tiles, search, routing and the opt-out release check), as `web/privacy.html` does, instead of saying the release check is the only one.
- [DOCS] Quick start: `QUICKSTART.md` describes the Rust stack. It used to describe a Go backend on port 8000, an nginx client, a Python profile and a 1.0.0 release, and it told friends to open the server over plain HTTP, which the apps refuse.

### Security
- [SECURITY] Server: the CSRF token is compared in constant time. A tile request that fails at every source returns a fixed message, and the upstream detail goes to the log only. The CARTO key branch, which was dead code, is removed.
- [SECURITY] Server: a request reloads only the data that changed, not every table. Migration 25 adds `pinpoint_domain_versions` and a trigger on each data table that bumps its version (audit M2). Not yet run against Postgres.
- [SECURITY] Auth: a wrong password no longer locks an account for everyone. Failed sign-ins count per account and client address (five in 15 minutes, then twenty in a day), and per account from any address (fifty an hour). A refusal applies only to the address that failed, a correct sign-in is never counted, and the owner is not locked out from another address. Audit M3.
- [SECURITY] Auth: setting up a second factor needs the account password. `POST /auth/mfa/enroll` takes `current_password`, checked under the password attempt limit, and the web and desktop clients send it. An account with no password is refused with `NO_PASSWORD`. This is the owner's decision after audit H1.
- [SECURITY] Server: the public `sync-status` and `auth/providers` routes no longer reload the whole database on every call. They answer from settings and timestamps, and anyone can call them without signing in. Other requests still reload every domain. A per-domain version is the remaining fix. Audit M2, in part.
- [SECURITY] Accounts: a save writes only the account columns this replica changed. It used to write the whole row from a copy that could be older than another replica's last write, so a password change or a deactivation made elsewhere could be undone. The write is checked against the saved baseline, and the baseline moves only after the commit. Audit M1.
- [SECURITY] Map: the loopback friends list (`GET /map/friends`) needs the per-launch token. Any app on the device could read friends' names and coordinates from the loopback port without it. The map page sends the token on that read. Audit M5.
- [SECURITY] Auth: setting up a new authenticator is refused while two-factor sign-in is on (409 `MFA_ENABLED`). A stolen session cookie used to replace the second factor, and that also switched MFA off, so the password alone was enough afterwards. Turning MFA off still needs a current code; a new authenticator after a lost one needs the admin reset. Audit H1.
- [SECURITY] Auth: guesses at the current password in the password change and the email change share one limit per account: ten per 15 minutes, counted before any guess is checked. A refused request learns nothing about the password it sent. Audit M4.

### Fixed
- [FIX] Desktop: the map no longer jumps several zoom levels per wheel notch or turns into empty boxes while zooming, and a tile that cannot be fetched is not retried on every frame.
- [FIX] Desktop: signing in with no server running says that the server cannot be reached, not the raw request error.
- [FIX] Android: the map overlay shows your own dot as soon as it opens when location permission is already granted. Before, the dot appeared only after a tap on Locate, so a granted permission looked like a broken one. A fix that arrives before the map style finishes loading is now drawn when it does. The dot leaves the camera where it is. Not yet run on a device. (BUG-80)
- [FIX] Web: the map's basemap follows dark mode once the friend pins load. Before, the friend pins could leave a light basemap in dark mode until the theme was switched again.
- [FIX] Web: stopping a share from its row can be undone for five seconds. The undo starts the share again with the same friend, direction, precision, label and pause state. A share that had already run out is not offered an undo. The service worker cache moves to v17. Accessibility review I-2.
- [FIX] Desktop: the Today screen's map-centre label shows three decimals instead of five, and an empty trail offers a Go to Map button. The note still saves the exact centre. Accessibility review I-14 and I-15.
- [FIX] UI: every close control (the sheets and the map and route headers) is spoken as Close, not as the multiplication sign.
- [FIX] Web: text fields and textareas take the control edge, which meets 3:1 against the field in both themes. The divider border was too faint to mark a field.
- [FIX] UI: the map category chips are 44 pt tall, the touch target. They were 40 pt; their fill, edge and radius are unchanged.
- [FIX] UI: corner radii come from one scale (0, 8, 12, 14 px, pill and round), and padding, margin and gap come from the six space steps (4 to 32 px). Values that sat between steps move to the nearest one.
- [FIX] UI: text sizes snap to one six-step type scale (12, 14, 15, 17, 20 and 26 pt or px), so nothing is below 12. Native sizes 11 pt and below become 12, and the web's odd rem sizes move to the nearest step.
- [FIX] Web: the product stylesheets take every colour from the tokens. Amber becomes the `status-warning` token, sky and teal become the accent, and the route and search screens follow the app theme. A test fails on any colour literal outside `tokens.css` and the basemap illustration.
- [FIX] Desktop: the 15 text labels that were 11 pt are 12 pt, the floor the accessibility review asked for. Layouts may shift by a pixel or two.
- [FIX] Web: the search box and the route start and destination fields have accessible names. They had only placeholder text.
- [FIX] Web: "Stop sharing" on the share sheet and the Revoke button on a sharing row ask before they stop a share, as saving a wider share already does. The map's SOS button is announced as "SOS, emergency alert", so the visible word is part of its name. The service worker cache moves to v15 so open clients load the change.
- [FIX] Desktop: a Mutex that a panicking thread poisoned no longer panics every later caller. The 183 `lock().unwrap()` calls in the client now recover the guard, as the server already does, so one failed background task cannot crash the window.
- [FIX] Build: with several binaries in the package, a bare `cargo run` stopped with "could not determine which binary to run", so `cargo run -- --backend <URL>` (in the README and QUICKSTART) failed. `default-run` now names `pinpoint-desktop`.
- [INFRA] Tests: the ignored live API test targets the Rust server and the demo seed from `scripts/demo.ps1`. It used to target a Go backend that is no longer in the repo, with accounts that no longer exist. It passes against the demo server.
- [FIX] Server: an unknown path or a wrong method gets the same JSON error as every other failure (`not_found` or `method_not_allowed`), not an empty 404 or 405. The request ID is echoed on those answers too, on every service.
- [INFRA] Tests: the Markdown link check reads the files git tracks, so an untracked scratch folder in the checkout no longer fails the gate. The folder walk stays as the fallback without git.

### Security
- [SECURITY] Desktop: the audit logger no longer prints each event to the console. Its login and sign-up events carried the account's email address, which then reached stdout and any captured console. The events stay in the audit logger; no sink writes them out.
- [SECURITY] Configuration: the server refuses to start, and names the variable, when `PINPOINT_SESSION_IDLE_MINUTES`, `PINPOINT_SESSION_MAX_DAYS`, `TRUST_PROXY` or `DATA_ENCRYPTION_KEY` is malformed. A bad value used to fall back to the default in silence, which could leave a longer session timeout in force.

## [4.0.0] - 2026-12-08

### Added
- [FEATURE] Live updates: messages and friends' locations arrive as server-sent events (`/api/v1/messages/stream`, `/api/v1/locations/stream`), so the web and native apps no longer poll every 5 to 30 seconds. The timers remain as a fallback while a stream is down. See ADR 0030.
- [FEATURE] Sharing: while any share is active, the Sharing screen and the web "Who can see me" card say how many people can see your location now. The line is hidden when nobody can.
- [FEATURE] Tracks: the Trips screen names your next distance milestone (10 km, 50 km, 100 km and so on) and how far there is to go.
- [FEATURE] Route: when the offline route is recalculated after leaving the route, stops you have already passed are dropped, so it no longer doubles back to them.
- [DOCS] Privacy: the public policy at `/privacy` now lists emergency alerts, check-ins, private notes, two-step sign-in, Google and GitHub sign-in, and the places, tracks and nicknames kept only on the device. It also says that sharing uses only the latest location, and that the private trail is the one history kept.
- [DOCS] Reference: the two Go and FastAPI-era API designs that were never built (`api-contract-reference.md`, `api-security-implementation.md`) moved to `docs/archive/`, with a note at the top of each. The implemented API is in `docs/reference/api-contract.md`.
- [SECURITY] Deployment: the compose stack ends an idle session after 30 minutes instead of 120. Set `PINPOINT_SESSION_IDLE_MINUTES` in `.env` to change it. The server run on its own still defaults to 120.
- [SECURITY] Dependencies: serde_json moves to 1.0.157, which fixes RUSTSEC-2026-0649 (RawValue from a map skips validation) and RUSTSEC-2026-0650 (stack overflow when parsing untrusted input into Value). `cargo audit` no longer reports them.
- [SECURITY] Admin password reset: the new password is saved to PostgreSQL before memory takes it. A reset that could not be saved used to leave the new password working in memory until the next reload. Now it answers 503 and nothing changes.
- [FIX] Friendships: a request or a response that cannot be saved is taken back out of memory and answers 503, so it is never shown as done when it was not saved.
- [SECURITY] Admin account changes: the name, role, active flag and rotation flag are saved to PostgreSQL in one statement before memory changes. A deactivation that could not be saved used to show as done and then come back on the next reload. Now the save answers 503 and nothing changes.
- [SECURITY] Sessions: revoking a session, or all of an account's sessions, removes the database row first and clears memory only once the row is gone. When the database refuses, sign-out, password change, session revoke and admin reset answer 503 and say so, instead of reporting success. A revoked session therefore cannot come back on the next reload.
- [FIX] Storage: a PostgreSQL write that fails in sessions, check-ins, locations, shares, messages, diagnostics, email changes and counters is logged as an error. It used to be dropped without a trace. Behaviour is otherwise unchanged: a failed write still leaves memory and the database apart until the next reload.
- [FIX] Repository: the in-memory store returns a storage error when an earlier panic poisoned its lock, and the Postgres runtime reports a failed build as an error. Neither path panics any more.
- [FIX] Server: a lock poisoned by an earlier panic is recovered, as the account store already does, instead of panicking every later request. The tile routes build their static headers without `unwrap`, the admin user view answers not-found when an account is erased mid-request, and the rate limiter no longer unwraps an oldest-request lookup.
- [INFRA] Tests: a ratchet counts `unwrap`, `expect` and `panic!` in the production code of the server, security and pattern modules. A file may not gain a site, and its allowance must come down when it loses one.
- [FIX] Auth: the sign-in, registration, anonymous, session and me handlers build their session headers without `unwrap`. A token that cannot be a header value now answers 500 and hands out no session, instead of panicking the request.
- [FIX] Server: when `DATABASE_URL` is set and Postgres does not answer, the server retries five times over about 25 seconds and then stops with a clear message. It used to start in memory, so writes were lost at the next restart while users saw them succeed. Unset `DATABASE_URL` to run without persistence.
- [INFRA] Server: `PINPOINT_LOG_FORMAT=json` writes the service logs as one JSON object per line, for log collectors. Text stays the default, and any other value keeps text.
- [INFRA] Dependencies: compatible updates to the locked crates (hyper, http, rustls, keyring-core, and others). The full suite passes against them.
- [FIX] Map tiles: the attribution header is ASCII ("(c) OpenStreetMap contributors"). The newer HTTP library refuses the copyright sign in a header value, which would have failed every tile response. The JSON attribution still shows the sign.
- [FIX] Friends: the share table no longer keeps rows for friendships that were removed. The service that owns shares deletes them at startup, and reloads ignore them in any case. No cross-service foreign key is added, because one role cannot grant and use it; the cleanup is the chosen design.
- [INFRA] CI: the Docker images for the combined server and the split services must build on every pull request. A weekly job runs the two ignored browser checks (route and offline map) with Puppeteer.
- [FIX] Server: a database with no accounts no longer stops every reload. Friendships and shares now reload from an empty users table, and a failed read still keeps the last good store. Found by the Postgres test for unfriending.
- [FEATURE] Sharing on Android: the background location service records the battery level in `battery.json` when it starts and at each fix, so the battery saver's 20% rule applies while sharing runs. It compiles against the Android 35 platform; it has not yet run on a device.
- [SECURITY] Messages: a test feeds malformed sealed-message fields (empty, bad base64, wrong lengths, random bytes, 1 MiB) to the recipient and sender paths. Each one is refused, and none panics.
- [SECURITY] Messages: a test flips every byte of a sealed message's ciphertext in turn and requires each change to fail authentication.
- [INFRA] Rate limits: tests pin the window edges: a burst is refused until the oldest request leaves the window, the wait reported is exactly that time, and a lowered limit never underflows.
- [INFRA] Docs: a test fails when a document names a `--bin` that `Cargo.toml` does not declare.
- [INFRA] CI: the iOS target is compiled on every pull request on a macOS runner. Until now only the release workflow built it, so an iOS break appeared at release time.
- [INFRA] API reference: a test fails when a route the server registers is missing from `docs/reference/openapi.json`, or the reference lists a route that no longer exists.
- [DOCS] API reference: `docs/reference/openapi.json` now lists the 70 paths and 81 operations the server registers, with cookie and CSRF security, the error envelope, and the request fields each handler reads. The earlier file described an archived backend (bearer tokens, validation errors) and listed 30 paths, several of which did not exist.
- [FIX] Friends: unfriending no longer brings a friend's share back. With Postgres, the share rows outlived the friendship and reappeared on the next reload; reloads now drop any share whose friendship is gone.
- [SECURITY] Account deletion: erasing an account removes every row that names it, as the users role that the Docker stack runs. Shares, the current location, check-ins, emergencies, the location history, private notes, pending e-mail changes and rate-limit counters used to stay behind, and the account row was scrubbed instead of deleted. A Postgres test pins the erasure.
- [SECURITY] Logging: a test fails when a log call in the server, the security modules or the service binaries names a password, token, session ID, recovery code or one-time code. Today none does.
- [SECURITY] Admin reset: an administrator's temporary password is flagged on the account (`admin_reset_pending`, migration 24) until the person chooses their own password. The flag shows in the account and in the admin user list, and every reset is still audited.
- [FEATURE] Admin reset notice: the desktop and Android change-password screen explains that an administrator set the temporary password, the web sign-in status says so too, and the admin user list badges the account until it is changed.
- [SECURITY] Admin: a test calls every admin route as a resident and as an anonymous caller, and requires a refusal with no change and no audit row. It also checks that an administrator's role change and password reset are audited, and that a demoted account loses admin reads at once.
- [SECURITY] Web client: every `innerHTML` sink under `web/app` is classified in `docs/security/web-dom-sinks.md` (constant, or escaped with `escapeHtml`). A Node test fails when a sink is added or removed without review, and checks that a hostile display name is escaped.
- [SECURITY] Keychain: on Windows the file fallback is refused, so no secret is written to the app-data folder without Credential Manager. On Android the master key is wrapped by a non-exportable Android Keystore key, and macOS refuses the file fallback. The Android path still needs a device run (SEC-47, #705).
- [SECURITY] Database: a separate `pinpoint_migrator` role owns the schema and runs the migrations through `pinpoint-migrate`. The service roles can read and write data but cannot create or alter tables, and a service refuses to start on an old schema. An existing database needs `db/migrate-to-migrator.sql` once; see `docs/DEPLOYMENT.md`.
- [SECURITY] Keychain: on Linux without a Secret Service, the app asks for a passphrase at launch and keeps no plain key file. The master key is derived from the passphrase with Argon2id. The first run asks for a new passphrase twice (SEC-47, #705).
- [SECURITY] Offline catalog: a remote offline catalog is used only with a valid Ed25519 signature at `catalog.json.sig`, under a pinned key. The owner's public key is pinned. A remote catalog is used only once a signed `catalog.json.sig` is published next to it; until then the bundled catalog is used (SEC-48, #706).
- [INFRA] Docs: a test fails when a relative link in any Markdown file points at a file that does not exist. The 375 links in the repository all resolve today.
- [INFRA] Server: account-deletion and migration diagnostics go through the tracing logger, with levels, instead of raw stderr lines.
- [INFRA] Server: every response carries an `x-request-id`. A safe ID from the caller is echoed back; otherwise the server makes one, so a report can be matched to a request.
- [INFRA] Web tests: the CI web-tests job runs the four static map and offline checks it was missing, and fails when a `web/app/test/*.mjs` file is neither run there nor declared browser-only.
- [INFRA] Repository: a secret scan (gitleaks) checks each pushed or pull-request commit for credentials and private keys, and fails the check when it finds one.
- [INFRA] Dependency audit: a test keeps `audit.toml` and the CI audit step accepting the same advisories, and fails when an accepted advisory has no reason on its line.
- [DOCS] Platforms: `docs/client-platforms.md` is the capability matrix for desktop, web, Android and iOS, checked against the code. ADR 0029 records how the remaining persistence moves behind AppState, one module at a time.
- [FEATURE] Sharing: a battery saver for background location. Turn it on under Background sharing in Profile, and sharing happens at most every five minutes. It also applies on its own when the battery is at 20% or lower, once the platform reports the level. Pinpoint never shares more often than the interval you chose.
- [FEATURE] Friends: give a friend a nickname that only you see, on this device. Their avatar shows initials on a colour that stays the same for them. Nicknames are never sent to the server or to the friend.
- [FEATURE] Places: arrival and leave alerts for saved places, checked on this device about every 30 seconds while the app is open. It is off by default; turn it on under Saved places in Profile. A place counts as left only once you are clearly past its edge, so GPS jitter does not cause repeated alerts.
- [FEATURE] Route: the shared route text carries the arrival time, for example "ETA 14:12 (in 12 min)".
- [FEATURE] Tracks: the Trips screen shows your totals: number of tracks, distance, time, climb where known, and your longest track.
- [FEATURE] Route: voice guidance on the web route page. Turn on the Voice button and each turn is spoken at 400 m, at 100 m and when it is due, with off-route and arrival announced once. It is off by default and remembered in this browser. It uses the browser's speech synthesis, so it needs a device with a voice. Native Android and iOS speech are not built yet.
- [FEATURE] Route: the offline route page has stop controls. Add up to six stops between A and B, typed as coordinates, remove any of them, and the route goes through them in order. A re-route from your position keeps the stops.
- [FEATURE] Route: the on-device router behind `/map/route` takes up to six `via` stops and routes through them in order, so an offline route can pass stops. The offline route screen does not offer stops yet; online routing already does.
- [FEATURE] Search: when the Pinpoint server cannot be reached, place search answers from the offline place index installed on the device (`packs/<region>/*-search.sqlite`), and says so. The index is read-only and shared with the offline index builder. Downloading the index with a region is not built yet.
- [FEATURE] Tracks: export any saved track as GPX or KML, and import the tracks in a pasted GPX or KML file. Imports read track points only, refuse oversized or malformed files, and never expand declared entities.
- [FEATURE] Tracks: on the Trips screen you can record a GPS track on this device, pause and resume it, and see its distance, time, moving speed and climb, with an elevation profile. Fixes worse than 50 m are skipped, saved tracks stay on the device, and recording stops when the app closes. Altitude appears where the platform reports it.
- [FEATURE] SOS: a friend who has an active share from you sees your unresolved alert on their live strip, with its own label and ring. The alert follows the same consent as your location and clears when you resolve it. There are no push notifications yet.
- [FEATURE] Place: "Edit in OpenStreetMap" opens the OpenStreetMap editor at the selected place, so a person can fix its name, address or opening hours there. The existing OSM button still opens the map view.
- [FEATURE] Place: "Check in here" on the place sheet records a check-in at that place with one tap. Check-ins are explicit, private to the account, and never tracked in the background.
- [FEATURE] Places: a saved place can be started from Today with Leave now. It routes from your location and starts guidance once the route is ready; without a located start, the route opens and nothing starts. Saved places sit under their category headings when all categories show.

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

### Added
- [FEATURE] Web: the emergency alert (SOS) is now in the web app. The People screen has an Emergency alert card: the first tap only asks for confirmation (it gives up after 15 seconds or on Escape), then the alert is sent with your browser's location, or with coordinates you type when there is no fix. Alerts are listed with Mark resolved and Reopen, as in the native client.
- [INFRA] Build: `scripts/clean-build.ps1` keeps build output from filling the disk. It trims a `target/` over 8 GB (incremental caches first, then the largest build folder), removes idle stray Pinpoint cargo targets left in the temp folder, and with `-Docker` prunes the BuildKit cache and dangling images, never volumes. An opt-in `post-commit` hook (`git config pinpoint.autoclean true`, or `all` to include Docker) runs it after each commit; AGENTS.md and CONTRIBUTING.md tell contributors and agents to build inside the checkout's `target/`.
- [SECURITY] Accounts: changing the email needs the current password, the authenticator code when two-factor is on, and a code sent to the new address; nothing changes until that code is entered. Mail is set with `PINPOINT_SMTP_*` (see `docker-compose.yml`); without it, email change stays off.
- [FEATURE] Accounts: every account has a generated username at sign-up, and the account panel lets you choose a unique one later (3 to 24 letters, numbers and single hyphens; names ending in a number stay reserved for generated names).
- [FEATURE] Compose: `docker-compose.packs.yml` fetches the Moldova pack once and serves it from the map service at `/map/packs/`, through the gateway's existing `/map/` route, so the browser basemap works in the Docker stack too.
- [DOCS] Packaging: `packaging/SIGNING.md` now lists the free distribution path (unsigned Windows and iOS builds, ad-hoc macOS, checksums) before the paid options. `packaging/icons/pinpoint-1024.png` and `pinpoint-master.svg` are a placeholder 1024 px icon rebuilt from the 192 px launcher artwork.
- [FEATURE] Native map: the desktop map window and the Android WebView show real friends, search places, show and follow your location, and guide a started route from it; the desktop Locate button follows you every five seconds.
- [INFRA] Geo: `docker-compose.geo.yml` adds self-hosted Nominatim and OSRM (car, foot and bicycle) and points the map service at them; `docs/SELF_HOSTED_GEO.md` is the runbook.
- [FEATURE] Map: the default basemap is the Moldova copy kept on your own server (`PINPOINT_PACK_DIR`), read from disk, so no tile request reaches the release host. `scripts/fetch-moldova-pack.ps1` downloads the pack and checks it against the manifest.
- [INFRA] Release: a tag builds every platform. Android AAB (Play upload) beside the APK; iOS unsigned IPA on a macOS runner; Windows setup .exe (NSIS via cargo-packager), silently installed, run and removed in CI; macOS DMG, ad-hoc signed; Linux `.deb` and AppImage (appimagetool pinned by SHA-256). Signing still needs the credentials listed in `packaging/SIGNING.md`.
- [DOCS] Security: `docs/security/keychain-master-key-plan.md` plans moving the fallback keychain master key out of the app-data folder (Android Keystore, DPAPI, passphrase). Plan only.
- [DOCS] Performance: `docs/performance/db-reload-plan.md` plans how to stop reloading the whole database on every API request and how to narrow the global store lock. Plan only; nothing is implemented yet.
- [FEATURE] Map: your location dot stays on the map and follows you. The locate button starts and stops following, a drag over the map stops the camera following but keeps the dot live, and a GPS hiccup no longer stops it.
- [FEATURE] Navigation: guidance names the next turn and its distance, moves on as you pass each one, recalculates when you leave the route, and says when you have arrived.
- [DOCS] Maps: `docs/goals/maps.md` sets the acceptance criteria, the providers and the diagnosis for the map goal.
- [FEATURE] Photo notes: each account can store 200 photos and 500 MB by default (`PHOTO_NOTE_MAX_COUNT`, `PHOTO_NOTE_MAX_MB`). A note that would pass either limit is refused with 507 `PHOTO_QUOTA_EXCEEDED`.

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

### Added
- [INFRA] Release: the tag workflow writes `SHA256SUMS.txt` with the SHA-256 of every asset, checks it with `sha256sum -c`, and attaches it to the draft release. A manual run keeps it as the `release-checksums` artifact and fails if an expected asset is missing.
- [DOCS] Security: publish-readiness threat model in `docs/security/threat-model-publish-readiness.md` (STRIDE, 17 findings, five publish blockers).
- [FEATURE] Native phone Chats tab: a badge shows the unread message count ("9+" above nine), and screen readers hear "Chats, 3 unread".
- [FEATURE] Native map: a "Sharing with you" strip above the phone tab bar lists the friends whose location you can see now, freshest first. A sunflower ring marks a location updated in the last 15 minutes, and tapping a chip flies the map to that friend. The strip steps aside for the menu, sheets, route planner and measure tool.
- [FEATURE] Native navigation: show the distance to the next maneuver in the route banner.
- [FEATURE] Native: the dark palette now matches the web shell (green accent, Sunflower for live), and a test reads `web/app/app.css` for both light and dark themes.
- [INFRA] Smoke: check the offline map catalog shape against a running server.
- [INFRA] CI: validate the goal prompt queue in the rust job.
- [INFRA] Web tests: pin route normalization edge cases.
- [FEATURE] Offline packs: remove an installed region with `DELETE /map/offline/<region>`; it refuses while a download runs and touches only that region's folder.
- [DOCS] Testing: add navigation, offline and goal queue rows to the test matrix in `docs/TESTING.md`.
- [FEATURE] Web Account → Server: shows which Pinpoint server you're on and opens the app on another one (https, or plain http only for this computer, as in the native client; credentials, paths and other schemes are refused) after a confirmation, remembering the last five servers. The app keeps talking only to its own origin, so sessions and message keys never cross servers.
- [FEATURE] Web map services: place search runs through interchangeable providers (`web/app/services.js`): the installed offline map, then the Pinpoint server, then data already on the device (saved and recent places, and names in the map tiles already loaded, accent-insensitive, nearest first). When the server is unreachable, search still answers from the device and says so; a new Account → Services card shows what is reachable right now (server version and storage, the search and routing services it uses, the map source) from same-origin data only.
- [DOCS] `future/mobile-and-desktop.md`: a proposal for a mobile look based on the redesigned web UI (shared tokens, four tabs, one sheet component) and a plan for Windows and Linux desktop apps (desktop layout, installers, signing, OS location, updates).
- [DOCS] Future plan: `future/mobile-ui-and-desktop-apps.md` proposes a shared mobile and web layout and visual tokens, and a phased plan for Windows and Linux desktop installers, signing and smoke tests.
- [INFRA] Goal queue: `goal/` now holds ten modular agent prompts with a claim/consume protocol (`scripts/goal.ps1`), shared project context and validation; prompts are deleted after their PR merges.
- [INFRA] Android: `scripts/android-smoke.ps1` installs, launches, focus-checks and crash-checks the debug APK and saves a screenshot; `docs/TESTING.md` documents the live publish check (`POST /api/v1/locations/me`).
- [INFRA] Native tests: click the place sheet origin and external map actions.
- [INFRA] Native tests: an egui interaction test types 47.01/28.86 into the real publish sheet and asserts Publish produces the 10 m manual fix; an API 37 emulator run with logged rects confirmed both fields, Publish and Use GPS (queued when offline).
- [INFRA] Native tests: a dispatch layer now maps publish/place sheet actions to pending requests, notices, errors and effect data; tests pin manual publish with 10 m accuracy, each GPS permission state, Save bookmark/notice, Copy/Share text and the origin/directions/open flags.
- [INFRA] Native tests: publish coordinates are validated with the 10 m manual accuracy, each GPS permission state maps to its step, and the place sheet's OSM/Google/Organic/Magic Earth URLs and Set-as-origin endpoint are pinned.
- [INFRA] Native tests: the place sheet's Save/Copy/Share effects are tested against a real bookmark store, the exact clipboard text and the exact `geo:` share URL; the app and view now use those helpers.
- [INFRA] Native tests: an egui interaction test clicks the real compact publish sheet's Publish and Use GPS controls and asserts each action.
- [INFRA] Native tests: an egui interaction test clicks the real compact place sheet's Directions, Save, Copy and Share controls and asserts each action.
- [INFRA] Native tests: an egui interaction test clicks the real route sheet's Route, Navigate, Share, KML, GeoJSON and Clear controls and asserts each action.
- [INFRA] Native tests: an egui interaction test clicks the real share sheet's Save and Stop controls and asserts their actions, with Stop enabled by an existing share.
- [INFRA] Native tests: an egui interaction test opens the real compact publish sheet through the modal gate, asserts background click/scroll isolation and focus on its close control; the publish body is the testable `draw_publish_sheet_view` and the close focus is one-shot.
- [INFRA] Native tests: an egui interaction test opens the real compact place sheet through the modal gate, asserts background click/scroll isolation and focus on its close control; the place body is the testable `draw_place_sheet_view`.
- [INFRA] Native tests: an egui interaction test opens the real route sheet through the modal gate, asserts background click/scroll isolation and focus on its close control; the route body is the testable `draw_route_sheet_view`.
- [INFRA] Native tests: an egui interaction test opens the real share sheet with the modal gate, asserts background click/scroll isolation, and focuses its label field; the sheet body is extracted as the testable `draw_share_sheet_view`.
- [FEATURE] Native: modal sheets contain keyboard focus to the sheet/gate layer, so Tab cannot focus the page behind them; an egui interaction test covers background click, scroll and focus.
- [FEATURE] Native: open sheets also block map scroll/pinch, and the gate swallows wheel scroll over the background while leaving the sheet's own scroll alone.
- [FEATURE] Native: open share, route, place or publish sheets consume pointer input so the map and page behind them cannot be clicked or dragged.
- [FEATURE] Native map: `/` focuses the search field when no sheet is open and no field has focus.
- [FEATURE] Native route: opening the route sheet focuses its close control once.
- [FEATURE] Native map: opening the compact place sheet focuses its close control once.
- [FEATURE] Native sharing: opening the per-friend share sheet focuses the sharing toggle once.
- [FIX] Native saved places: validate latitude and longitude ranges before a place is saved.
- [FIX] Native messages: test the send-draft rules.
- [FEATURE] Native messages: opening a chat focuses the composer so the soft keyboard is ready.
- [FEATURE] Native: tapping above the compact "More" bottom sheet closes it, matching the web drawer's map-tap dismissal.
- [FEATURE] Web: the place sheet and route panel take focus when they open and return it to the map when they close.
- [FEATURE] Web messages: opening a chat focuses the composer; below 981 px the drawer closes and hands off to the message sheet.
- [FEATURE] Web sharing: the share sheet takes focus when it opens; below 981 px the drawer closes and hands off to it.
- [FEATURE] Web: below 981 px the drawer moves focus to its close button when it opens, Tab and Shift+Tab wrap inside the sheet, the page behind is inert so it cannot take focus, and closing (Escape, map click or the close button) returns focus to the toggle; the wide side column leaves focus and Tab alone.
- [FEATURE] Web search: ArrowDown moves from the search box into the results, ArrowUp/ArrowDown cycle them, Enter opens the focused place, and Escape returns focus to the search box.
- [INFRA] CI: a `web-live` job builds and starts the server, then runs headless-Chromium checks for the `/` shortcut (bare focus, in-field typing, modifier and open-drawer blocking), the drawer (opening, inside clicks, Escape at 1280 and 700, focus into the narrow sheet, Tab wrap-around, inert background, map-click dismissal, 1280/900/700 layout), the route sheet (takes focus from the map menu, Escape closes and returns focus to the map), the place sheet (map click opens, takes focus, Escape closes and returns focus to the map, reverse geocode stubbed so no tiles or Nominatim), search result keyboard access (ArrowDown, Enter, Escape), the share handoff (drawer closes, sheet takes focus, isolation lifted) and the message handoff (drawer closes, composer takes focus).
- [FEATURE] Web: pressing `/` focuses the place search box when not typing and no drawer, sheet or dialog is open; the predicate is a tested module served at `/search-shortcut.js`.
- [FEATURE] Native map: `+`/`=`/`-` zoom, `0` resets the view, `F` fits pins, `L` locates and `R` refreshes when no dialog or text field owns the keyboard; the map buttons show the shortcuts on hover.
- [FEATURE] Web: clicking the visible map closes the open drawer; the outside-click predicate is a tested module served at `/drawer-dismiss.js`.
- [INFRA] Release: the macOS job now builds, checks and packages `pinpoint-server-macos-$VERSION.zip` (`/health`, `/privacy`, `/`), and the release job validates and attaches it next to the desktop app bundle. v3.0.0 now carries the 5,432,742 B macOS server asset.
- [FEATURE] Web map layers: the layers panel offers Streets, Satellite (EOX Sentinel-2 cloudless 2016, CC BY 4.0, as a hybrid under roads and labels) and Offline map types, plus 3D buildings and Terrain (hill shading and raised relief from Terrain Tiles on AWS), with the camera tilting for 3D. All are opt-in and stored per device; the CSP admits exactly the two new tile hosts, the attribution shows their credits, and the privacy page now lists every optional map provider (ADR-0026).
- [FEATURE] Web: friend requests, shares and friend locations (list and map pins) refresh every 30 s while the page is visible, and at once on returning to the tab, reconnecting or opening Friends/Sharing, matching the native client's polling. Offline ticks keep what is on screen and a focused list is not rebuilt.
- [INFRA] Web tests: the navigation test now pins the drawer's bottom-sheet CSS and its 981 px right-column override (`left: auto`, `right: 0`, `width: 380px`, column divider).
- [INFRA] Release: the Linux job now builds, checks and packages `pinpoint-server-linux-x64-$VERSION.zip` (`/health`, `/privacy`, `/`), and the release job validates and attaches it next to the Windows server ZIP. v3.0.0 now carries the 6,489,283 B Linux server asset.
- [FEATURE] Native desktop: the "More" drawer opens as a right-hand side panel on wide windows (the map/details column shrinks); narrow windows and phones keep the bottom sheet. A breakpoint test pins the 820 pt switch.
- [FEATURE] Native: Escape closes the "More" drawer unless a dialog or bottom sheet is open.
- [FEATURE] Native: Escape also closes the route planner, unless a dialog or sheet above it is open; both use the tested `escape_dismisses` helper.
- [FEATURE] Native: Escape closes the share sheet unless a crash/update dialog is above it; the shared escape decision table now covers all four cases.
- [FEATURE] Native: Escape closes the map publish/selected-place bottom sheets (unless a dialog, share sheet or the route planner is above them); the sheet-target table is unit-tested.
- [FEATURE] Native: Escape closes the update dialog and persists the same dismissed-tag preference as "Later".
- [FEATURE] Native: Escape closes the one-time recovery-code modal (unless a crash/update dialog is above), and the surfaces below treat it as blocking.
- [FEATURE] Native: Escape closes the crash-report dialog like "Close" (marks the report seen, keeps the file), unless the update dialog is above.
- [FEATURE] Native: clicking the map outside the 820–1100 px drawer overlay dismisses it; a pure hit-test helper is unit-tested.
- [INFRA] Native: drawer post-actions go through a pure `drawer_changes` helper; unit tests cover the compact/desktop Publish branch and close/refresh behavior.
- [INFRA] Screenshot mode: `PINPOINT_SCREENSHOT_SIZE=WxH` overrides the evidence window size; the 700x800 capture confirms the drawer stays a bottom sheet below 820 pt.
- [INFRA] Release job: the downloaded APK is re-verified with `apksigner`; a tag release fails if it still carries the throwaway build key.
- [INFRA] `scripts/check-release.ps1` now also asserts a running server's `/privacy` names the Cargo version, so an embedded stale policy fails the check.
- [INFRA] CI `rust` now builds and starts `pinpoint-server` and runs the full release check (`-SkipApk`) against it, so `/health` and `/privacy` are gated on every push and PR.
- [INFRA] The release workflow's Windows job now also asserts `/privacy` names the Cargo version before packaging the server ZIP.
- [INFRA] A release `verify-windows` job extracts the downloaded Windows ZIPs, runs the packaged desktop `--help` and server, and requires the crate version, `/health`, `/privacy` and `/` to pass before drafting.
- [INFRA] Release `verify-linux` and `verify-macos` jobs run the downloaded bundles: Linux under Xvfb with a screenshot, macOS by opening `Pinpoint.app` and requiring it to stay alive.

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
### Added
- [INFRA] Release smoke: Linux launches the packaged binary under Xvfb and writes a screenshot, and macOS opens `Pinpoint.app` and checks the process stays alive before packaging.
- [INFRA] Desktop packaging: macOS now ships a `Pinpoint.app` bundle with Info.plist/icns and Linux ships `pinpoint.desktop` + icon, both validated in the release jobs.
- [INFRA] v3.0.0 release also attaches `pinpoint-desktop-macos-3.0.0.zip` (6,131,546 B); the tag workflow builds a macOS ZIP from now on.
- [INFRA] Release workflow: a macOS job builds `pinpoint-desktop`, checks `--help`, packages a README ZIP and the release job verifies and attaches it.
- [INFRA] v3.0.0 release also attaches `pinpoint-desktop-linux-x64-3.0.0.zip` (10,057,368 B); the tag workflow builds a Linux desktop ZIP from now on.
- [INFRA] Release workflow: a Linux x86_64 job builds `pinpoint-desktop`, checks `--help`, packages a README ZIP and the release job verifies and attaches it.
- [INFRA] Release job: the downloaded Windows ZIPs are extracted and checked for the expected `pinpoint-desktop.exe`/`pinpoint-server.exe` and README version before the draft is created.
- [INFRA] Release workflow: the Windows job checks `pinpoint-desktop.exe --help`, starts `pinpoint-server.exe`, and asserts `/health` reports the Cargo version and `/` returns HTML before packaging.
- [INFRA] Release workflow: a `windows-latest` job builds `pinpoint-desktop.exe` and `pinpoint-server.exe`, packages both ZIPs with dynamic READMEs, and the release job attaches them next to the APK.
- [INFRA] v3.0.0 release assets now include `pinpoint-desktop-windows-x64-3.0.0.zip` and `pinpoint-server-windows-x64-3.0.0.zip`; the server zip serves the embedded web client, so no separate web bundle is needed.
- [INFRA] Release dry run: `workflow_dispatch` now executes the release job's checkout, `aapt` install and downloaded-APK check, skipping only the draft creation.
- [INFRA] Release workflow: drafts now use `RELEASE_NOTES.md` as the body and re-run `check-release.ps1 -Apk` on the downloaded artifact before drafting, so a generic body or mismatched asset cannot ship.
- [INFRA] The tag release workflow now runs `scripts/check-release.ps1 -Apk` against the universal APK before drafting, so versionName/versionCode/ABI drift blocks the release.
- [INFRA] Release consistency: `scripts/check-release.ps1` compares Cargo, Android Gradle, iOS plist, the web cache marker, `/health` and an APK's versionName/versionCode; CI runs the metadata checks and the router tests assert `/health` matches the crate version.
- [FEATURE] Auth: GitHub OAuth 2.0 sign-in alongside Google, using the primary verified address from `/user/emails` and the same state/PKCE/no-auto-link rules.
- [FEATURE] Native map: right-click actions (directions from/to here, measure from here, add note here, copy coordinates) and a distance-measure HUD with numbered points, live total, undo and clear.
- [FEATURE] Web map: friend pins now show the friend's name above the precision circle; the labels are DOM markers, so they also render on the offline basemap that has no glyphs.
- [FEATURE] Web map: right-click/long-press actions (directions from/to here, measure from here, add note, copy coordinates) and a distance tool with numbered points, live total, undo and clear; `web/app/measure.js` is a pure module served same-origin.
- [FEATURE] Web: wide screens now keep the section cards in a right column with a full-bleed map and top-left search, MapLibre gains compass/pitch and fullscreen, and the zoom/fullscreen controls stay clear of the mobile tab bar; the Midterm 2 map, Today and notes screenshots were regenerated from this build.
- [FEATURE] Native: the friend list on the map screen now says how old each location is (`just now`, `5m ago`, `2d ago`), matching the web client and using the existing freshness thresholds.
- [FEATURE] Web: the friend-locations list now says how long ago each friend last shared a location (`just now`, `5m ago`, `2d ago`), so stale data is not mistaken for a live position.
- [FEATURE] Auth: optional Google OAuth 2.0 sign-in (authorization code + PKCE) with a single-use state bound to an HttpOnly cookie, a verified-email requirement, no automatic email linking, the same opaque session as password login, and an anonymous per-client throttle; disabled unless the client credentials are configured.
- [DOCS] Analysis: system models page with the topic, subject, objectives, functional/non-functional/CIA requirements, use-case, sequence, activity, state, ER, component and deployment diagrams, and the threat-to-use-case mapping for the Midterm 1 deliverables.
- [FEATURE] Web: the tab bar now opens real per-section screens (Friends, Sharing, Today, Chats, Account) instead of scrolling one long drawer, and the map has its own basemap (Offline/Streets) and layer (Friends/Trail/Notes) control.
- [DOCS] API contract: the as-built page now records the accuracy bound, the registration and anonymous-sign-up validation rules, the character-count convention, and that only a pending friend request can be answered.
- [FEATURE] Admin: both consoles can require or clear a password rotation without resetting the password; the admin user PATCH accepts `must_change_password` and audits the change.
- [FEATURE] Web admin: resetting a password now opens a masked form with a user picker and a clear-MFA checkbox instead of a browser prompt.
- [FEATURE] Native admin: the users list flags accounts that still need to change a temporary password and accounts with MFA enabled.
- [FEATURE] Native admin: create a user with an email, display name, role and temporary password; the account must change the password at first sign-in.
- [FEATURE] Native sharing: name a share with an optional label and see it in the active-shares list; editing an existing share keeps the label.
- [FEATURE] Web sharing: an optional label names a share (for example "Work trip") and appears in the shares list; the server already stored the field.
- [FEATURE] Native admin: issue a temporary password for another account (optionally clearing MFA); the reset revokes the account's sessions and forces a rotation at next sign-in.
- [FEATURE] Friends: the web list can cancel an outgoing request or remove an accepted friend, and native sent requests have a Cancel button; the server already allowed either participant to end the friendship.
- [FEATURE] Map: long-press a point to start a private note there; the Today form shows the pinned coordinates and falls back to the map centre when no point is pinned.
- [FEATURE] Admin console: the users table flags accounts that still need to change a temporary password.
- [FEATURE] Web: a same-origin app manifest (name, standalone display, theme colour, SVG icon) so the client can be installed to a home screen; no new third-party assets.
- [FEATURE] Admin console: create a user with an email, display name, role and temporary password; the account is forced to change that password at first sign-in.
- [FEATURE] Messages: keep up to eight previous peer public bundles locally (native keychain, web localStorage) and try them newest-first when verifying, so history stays readable after a friend changes device/key; the safety number still flags the change.
- [FEATURE] Native map: a 1-2-5 metric scale bar in the lower-left corner, derived from the Web Mercator metres-per-pixel at the current centre and zoom.
- [FEATURE] Messages: a dedicated `pinpoint-messages` service (port 8007) in the compose stack with a gateway route and a least-privilege `pinpoint_messages` database role; the combined `pinpoint-server` still mounts the same router.
- [FEATURE] Messages: compare and locally verify a friend's safety number on web and native; a changed fingerprint is flagged as Changed and asks for a new comparison. The record stays on the device (keychain/localStorage) and is never sent to the server.
- [FEATURE] Map: private note markers show their photo as a thumbnail (JPEG/PNG, owner-only), with the pencil glyph as fallback when a note has no photo. The service worker cache is now `pinpoint-offline-v8`.
- [FEATURE] E2E messages: 1:1 text between accepted friends with X25519 + HKDF-SHA256 + AES-256-GCM and Ed25519 signatures, a ciphertext-only server, safety number, unread counts and read receipts on web and native. This is an ECIES construction, not the Signal Protocol; see ADR-0023 and `docs/messaging.md`.
- [DOCS] Midterm 2 package: report and PDF, 13-slide deck and PDF, demo script, printable handout, pre-flight checklist, Q&A, admin runbook and evidence reviews under `docs/midterm2/`.
### Fixed
- [FIX] Distance labels: a folded zero (single-point measure) no longer renders as `-0 m`; the formatter clamps distances to zero.
- [FIX] Native: the change-password form counts characters instead of UTF-8 bytes, and the register form applies the server's password rule before sending, so a 4–7 emoji password is rejected in the form; a blank email now explains itself instead of doing nothing.
- [FIX] Web: the register, change-password and admin temporary-password forms count characters like the server instead of UTF-16 units, so a 4–7 emoji password is rejected before the request instead of by the server.
- [FIX] Web: the 5-second message poll now skips accounts with no friendships, so an idle friendless tab no longer sends two requests every 5 seconds; pending requests keep polling because the other side can accept.
- [FIX] Native sign-out: a session the server has already expired now signs out locally instead of reporting a failed logout, and a refresh that meets a 401 returns to the sign-in screen instead of leaving every action erroring.
- [FIX] Native admin: the reset-password button counts characters, not UTF-8 bytes, so a multibyte temporary password that meets the server's 8-character minimum is accepted.
- [FIX] Native: when a password change revokes every session, the client returns to the login screen instead of an empty map with a revoked session.
- [FIX] Admin: setting `must_change_password` through the user PATCH now persists to PostgreSQL, so the forced rotation survives a store refresh instead of reverting.
- [FIX] Native: the trip check-in and kiosk note fields stop at the 2000-character server limit.
- [FIX] Native: the message composer and both place-search fields stop at the documented limits (2000 and 120 characters).
- [FIX] Web admin: the create and reset password fields now stop at the server email, name and password limits.
- [FIX] Search: the shared query limit is 120 characters, matching the map proxy, so client validation and the server agree.
- [FIX] Clients stop accepting email, name, password, search and username input at the server limits, so oversized text is caught while typing instead of failing the request.
- [FIX] Validation: name, password and search limits now count characters instead of UTF-8 bytes, so non-Latin input is accepted at the documented limits.
- [FIX] Native admin: the temporary password is cleared from the reset field after a reset request, so it does not linger on screen.
- [FIX] The app-lock test no longer fails when the random Argon2id hash happens to contain the PIN digits; it parses the record and checks the PIN is only stored as a hash.
- [FIX] Auth: registration and login trim and case-fold email addresses, so a differently capitalized or padded address no longer creates a duplicate account or blocks sign-in.
- [FIX] Web sharing: clearing the label field now removes the stored label instead of silently keeping it.
- [FIX] Web: any authenticated 401 now returns to the login form immediately instead of leaving a signed-in shell full of failed actions.
- [FIX] Native account deletion now warns that the private trail, notes and messages are erased too.
- [FIX] Web: a temporary-password account skips the authenticated refresh and message polling, so the Account panel is not flooded with 403 responses while the password is rotated.
- [FIX] Web: message polling pauses while the tab is hidden, resumes on visibility, and never overlaps itself, so a background tab stops making requests every five seconds.
- [FIX] Web: the service worker is network-first for the app shell, so a deployment reaches installed clients on the next load instead of being pinned behind an unchanged worker; the cache is bumped to v9 and API calls bypass it entirely.
- [FIX] Native sharing: editing an existing share keeps its current expiry by default instead of extending a short share to 24 hours; an expired share still defaults to a fresh day.
- [FIX] Web: a legacy share whose expiry is beyond seven days no longer offers "Keep current" (the server cap rejects it); the form defaults to 24 hours.
- [FIX] Web: Escape closes the topmost place, sharing, route or chat sheet; the admin overlay and the sharing drawer keep priority.
- [FIX] Web: an account flagged for a temporary-password change now opens the Account panel with a prompt instead of failing every tab; the delete-account note lists the private trail, notes and messages it erases.
- [FIX] Web map: MapLibre zoom controls are 44x44 px and the search field is 40 px tall, meeting the mobile touch-target minimum.
- [FIX] Web: Escape closes the sharing drawer and returns focus to its toggle; the closed drawer stays out of the accessibility tree.
- [FIX] Messages: a native send failure now surfaces the error and restores the composer text instead of silently dropping the message.
- [FIX] Compose: a fresh Postgres volume no longer dies in `db/init/03-fks.sql` before the services create their tables; the FK script skips with a notice and is re-run with `02-grants.sql` after first boot.
- [FIX] Messages: native thread and inbox timestamps now render in the device's local time with the date for older messages instead of raw UTC; the web Chats tab shows the unread count.
- [FIX] Messages: the safety number is now a symmetric pair value (canonical user-id order plus both bundles), so both friends see the same string; old peer-only records show Changed and must be compared again.
- [FIX] Messages: the native thread polls while open so incoming messages appear without re-entering, the More tile shows the unread count, read state is written only when a friend's message is actually unread, and deleting a web account removes its local message identity.
- [FIX] Messages: first use in two web tabs now stores one identity transactionally instead of letting both tabs publish different bundles, which made one tab's messages undecryptable.
- [FIX] Native Today: action errors are surfaced, the note draft clears only after a successful POST and only if unchanged, refresh sections load independently, and a 401 clears private lists without letting an in-flight refresh cross accounts.
- [FIX] Location permission: Android now requests fine and coarse location in one dialog (Android 12+ ignores a fine-only request), asks on the first map view, retries the fix after a grant, and receives one-shot GPS updates through a broadcast receiver. The web client asks once after sign-in and reports the real geolocation error. Native map controls use a solid fill so their glyphs stay readable over the light basemap.
### Security
- [SECURITY] Split services: the auth, users, locations, map, messages, diagnostics and admin binaries now apply the same baseline headers and `no-store` policy as the combined router, so a split deployment cannot serve unprotected responses.
- [SECURITY] map: search, reverse-geocode and route answers now carry `Cache-Control: no-store` because they contain the query or coordinates; tiles keep their public one-hour cache.
- [SECURITY] rate limit: 429 responses now carry `Retry-After`, so a client that hits the auth, write or map throttle waits for the window instead of retrying in a tight loop.
- [SECURITY] API responses now carry `Cache-Control: no-store`, so a browser or intermediate cache on a shared device cannot replay another account's locations, notes or sessions; static assets keep their own cache headers.
- [SECURITY] Web: the CSP no longer allows inline styles; all CSS is same-origin or applied through the CSSOM, so `style-src` is `'self'` and the ZAP medium finding is gone.
- [SECURITY] Private note labels, messages and photos are AES-256-GCM encrypted at rest when `DATA_ENCRYPTION_KEY` is set, with legacy plaintext rows still readable and an invalid key refusing to start; ADR-0025.
- [SECURITY] Location publishes reject an accuracy outside 0 to 10,000,000 meters, matching the client validation; a crafted request can no longer store a negative or absurd precision.
- [SECURITY] Login and registration password/TOTP inputs are cleared on submit and after a successful sign-in, so credentials do not linger in hidden forms.
- [SECURITY] Dependencies: updated `cookie` to 0.18.3 for RUSTSEC-2026-0594 (private-cookie nonce reuse after fork); Pinpoint uses opaque session cookies, not the affected private-cookie API.
- [SECURITY] Registration now validates the email address (format, character count and display controls), matching the admin create path; malformed or bidi addresses are rejected.
- [SECURITY] Diagnostic app-version strings reject display controls and count characters, so a crafted version cannot reorder the admin diagnostics table; invalid values fall back to the server version.
- [SECURITY] A rejected friend request can no longer be flipped to accepted by the receiver; a fresh request from the sender is required.
- [SECURITY] Email validation counts characters and rejects Unicode bidi/control characters, so a crafted address cannot spoof the admin user list and multibyte addresses at the 254-character limit are accepted.
- [SECURITY] Recovery-code inputs are cleared on submit and cancel, so the one-time code does not linger in the web or native UI after a failed recovery.
- [SECURITY] Bookmark files are created owner-only (`0600`) on Unix and the app-data directory `0700`; the security docs now state the AES-GCM bookmark primitives are not wired by default instead of implying encryption at rest.
- [SECURITY] Anonymous sign-up validates the device name against the display-name rules and bounds the optional public key, so an anonymous account cannot store an oversized or spoofing name.
- [SECURITY] Diagnostic reports reject Unicode bidi controls as well as C0/C1, so a report cannot reorder the text an administrator reads in the diagnostics console.
- [SECURITY] Private-note labels reject control characters and messages reject Unicode bidi controls, so a crafted note cannot spoof the owner's note list or map labels; newlines remain allowed in messages.
- [SECURITY] Check-in notes are trimmed, capped at 2000 characters and reject control/bidi characters, so one request cannot store an arbitrarily large or spoofed note.
- [SECURITY] Display names and share labels reject Unicode bidi control characters, so a crafted name or label cannot visually reorder or spoof the text shown to friends.
- [SECURITY] Share labels reject control characters as well as the 120-character cap, so a label cannot inject line breaks or terminal escapes into the share lists.
- [SECURITY] Cached sessions are re-validated against PostgreSQL on every authenticated API request, so revocation on another replica (logout-all, password change, admin reset, deactivation) takes effect on the next request instead of waiting for the idle timeout; static assets skip the lookup.
- [SECURITY] Admins can issue a temporary password for another account (optionally clearing its MFA); the reset revokes every session, forces a rotation at next sign-in, and is recorded in the admin audit log.
- [SECURITY] The tile proxy rejects x/y coordinates outside the requested zoom level before contacting an upstream provider.
- [SECURITY] Display names are capped at 100 characters on registration, admin creation and profile updates, and share labels at 120, instead of accepting a body-sized string.
- [SECURITY] Admin user creation is recorded in the append-only admin audit log with the actor and created handle.
- [SECURITY] Deactivating an account revokes its sessions immediately, and the session middleware rejects a session whose account is inactive or missing, so a disabled user cannot keep using an old cookie.
- [SECURITY] HTTPS sessions use the `__Host-pinpoint_session` cookie (`Secure`, `Path=/`, no `Domain`), so a sibling subdomain cannot overwrite the session; loopback HTTP keeps `session_id` and logout clears both names.
- [SECURITY] Location history is pruned hourly by the locations service, so trail points older than the documented seven days are deleted even when the user stops publishing.
- [SECURITY] The public map proxy is capped per client (tiles 1200/min, search/reverse 60/min, route 120/min), protecting the upstream OSM providers from proxy abuse.
- [SECURITY] The bundled nginx gateway overwrites X-Forwarded-For with the direct client address, so a spoofed header cannot rotate per-client rate-limit keys.
- [SECURITY] Public diagnostic reports are capped at 10 per hour per client, closing the last unauthenticated public write endpoint.
- [SECURITY] Authenticated unsafe API requests are capped at 120 per minute per account (per replica), on top of the per-client auth throttles.
- [SECURITY] Login (30/5 min), registration (10/h) and anonymous/recovery (20/10 min) are throttled per client IP with a keyed HMAC; raw addresses are never stored, the deployment proxy must overwrite `X-Forwarded-For`, and the limiter is per replica.
- [SECURITY] Sessions also have an absolute 30-day ceiling (`PINPOINT_SESSION_MAX_DAYS`) on top of the sliding idle timeout, so a stolen cookie cannot live forever even if it is used regularly.
- [SECURITY] Expired session rows are pruned from PostgreSQL when a new session is created, so "until expiry" is a real deletion rather than only a rejected lookup.
- [SECURITY] Admin user creation now fails closed when PostgreSQL cannot persist the row and only accepts resident/admin/administrator roles, instead of returning an account that exists only in memory.
- [SECURITY] New location shares default to a 24-hour expiry on native and web (an existing "until off" share keeps its choice); the server rejects expiries in the past or beyond 7 days.
- [SECURITY] Admin-created accounts now write the forced password change to PostgreSQL with the row, so a restart or another replica cannot drop the flag and serve the temporary password as a normal account.
- [SECURITY] Every response now also carries `Permissions-Policy` (geolocation for this origin only; camera, microphone, payment and USB denied), `Cross-Origin-Opener-Policy` and `Cross-Origin-Resource-Policy` both `same-origin`, and `X-Permitted-Cross-Domain-Policies: none`.
- [SECURITY] Login performs the same Argon2 verification for unknown or inactive emails, so response timing no longer reveals whether an account exists.
- [SECURITY] Admin user creation no longer falls back to a shared default password: a password is required and the account is flagged `must_change_password` so the temporary credential must be rotated at first sign-in. Until it is rotated, the shared session middleware allows only password-change, logout, session and `/auth/me` routes.
- [SECURITY] Disabling MFA now requires a valid unused TOTP code through `POST /api/v1/auth/mfa/disable`; the cookie-only `DELETE /auth/mfa` route is removed, so a stolen session cannot remove the second factor.
- [FIX] `POST /api/v1/auth/anonymous` returns `409 ALREADY_SIGNED_IN` while a session is active, so repeated taps cannot create duplicate anonymous accounts or sessions.
- [SECURITY] Emergency alerts publish the latest point without reactivating paused shares; the point is written directly to PostgreSQL.
- [SECURITY] The session cookie is `Secure` on HTTPS, and every response (including API JSON and 401/403) now carries HSTS, `nosniff`, `X-Frame-Options: DENY` and `Referrer-Policy: no-referrer`.

## [2.6.1] - 2026-11-18
### Added
- [FEATURE] Native Today: the desktop/Android client now has a Today tab with the owner-only 24-hour trail list, the trail drawn on the map, a text-note composer at the map centre, and a private-notes list with delete. Photos remain available in the web client.

## [2.6.0] - 2026-11-18
### Added
- [FEATURE] Native UI: one shared dark theme from the web palette, a compact top bar with a scrollable screen tab row, filled/padded cards, 44 pt touch targets, and a map-first map screen shared by desktop and Android.
- [FEATURE] Today: a private 24-hour location trail recorded from your own published locations, shown as a list and a map line. Owner-only; no friend access.
- [FEATURE] Private notes: text and an optional JPEG/PNG photo attached to a place, stored on your account and shown as map markers. Owner-only; photo size is bounded and validated.
### Fixed
- [FIX] Web: the service worker no longer caches `/api/` or `/map/` GET responses, so shares, friend locations and the trail update immediately after a change instead of serving a stale cached reply.
- [FIX] Web: the app opens with a clear “Choose a map” prompt instead of a blank surface; the drawer is a solid, scrollable panel with the offline prompt inside it, and the mobile header no longer overflows.
 
## [2.5.2] - 2026-11-17
### Fixed
- [FIX] Friends: friend requests, accepts and removals now write directly to Postgres instead of a whole-store snapshot. On the multi-replica deployment a request could be acknowledged and then wiped before it was persisted, so the receiver never saw it.

## [2.5.1] - 2026-11-17
### Fixed
- [FIX] Web: the anonymous recovery code panel now sits above the fixed map shell, so the code and “I saved it” are visible and clickable on desktop and mobile.
- [FIX] Map: the local router resolves the catalog layout `packs/<region>/<region>.graph.bin` after an install (and still accepts the legacy root file), so `/map/route` works on a default map server without `PINPOINT_ROUTER_GRAPH`.
- [FIX] Sharing: exact shares keep full coordinates; create/update/delete write shares directly to Postgres instead of a whole-store snapshot, so a stale replica cannot resurrect a paused or revoked share.
- [FIX] Privacy: check-ins and emergency alerts require authentication and are owner-scoped; exact shares and the private-location paths now have regression tests.

## [2.5.0] - 2026-11-17
### Added
- [FEATURE] Web sharing: a deliberate consent sheet with a named/precision/timed summary and confirmation before granting or widening a share; the "Who can see me" list shows friend, precision, active/paused/expired state and expiry, with one-click revoke and a "Share again" path for expired shares; editing precision preserves the existing expiry.
- [FEATURE] Map: a "covers this view" hint in the Maps panel when the map center falls inside a catalog region that is not active, with Download (idle) or Show (installed).
### Fixed
- [FIX] Sharing: the server validates updates before mutating, rejects unknown precision/direction instead of falling through to exact coordinates, hides incoming `from_friend` rows from "Who can see me", and the consent tests cover owner-only PATCH/DELETE, expiry, invalid values and incoming-share filtering.

## [2.4.0] - 2026-11-17
### Added
- [FEATURE] Map data: a runtime region catalog (`catalog.json` in `pinpoint-maps`) and a manifest-driven multi-region installer replace the hardcoded Moldova pack, so a country can be added without an app release; GitHub Releases hosts assets (2 GiB cap, `maxzoom` reduced when needed), legacy root-level Moldova files migrate into `packs/moldova/`, and an opt-in OpenFreeMap basemap provides worldwide online viewing (ADR-0021).
- [FEATURE] Mobile/desktop map: a region picker lists catalog regions with transfer size and installed/update state, downloads one region at a time, serves `/packs/<region>/<file>` with Range requests, and shows the active pack from `/map/config`.
- [FEATURE] Data pipeline: `build.ps1` builds and gzips the native routing graph and records the source SHA-256/size; `catalog.ps1` merges schema-1 entries; `pinpoint-maps` publishes releases, `catalog.json`, a JSON Schema/validator and `build-region.yml` (weekly Moldova + Romania, Ukraine dispatch-only, `dry_run` support).
### Changed
- [FEATURE] Android WebView: the online tile cache is enabled (`LOAD_DEFAULT`) so OpenFreeMap's `max-age` works; loopback assets still revalidate.
### Fixed
- [FIX] Map data: catalog versions accept both `YYYYMMDD` and `YYYY-MM-DD`, the source SHA-256 stays in the manifest rather than the catalog, local builds publish `local:<filename>` instead of the build path, and the free-space check compiles cleanly on 64-bit Unix.

## [2.3.0] - 2026-11-17
### Added
- [FEATURE] UI: a cartographic forest/amber visual refresh — serif Pinpoint wordmark, a split auth field panel with coordinates and the "only shares when you do" line, a compact mobile auth sheet, consistent map-window header and route panel, and an amber route line.
### Changed
- [FEATURE] Mobile/desktop map: the routing graph is downloaded as `moldova.graph.bin.gz` (45,338,586 B) and decompressed while streaming, so the offline install transfers 139 MB instead of 204 MB while still installing the same 110,858,815-byte verified graph (204 MB on disk).
### Fixed
- [FIX] Offline demo: an install is published only after the map reopens and the pack list refreshes, and errors from a map that was already replaced are ignored. This removes the race that made the update/reopen smoke test flaky. The compressed-install progress test now holds the graph transfer open after its first chunk, so observing partial progress no longer depends on CI scheduling.

## [2.2.0] - 2026-11-17
### Added
- [FEATURE] Mobile/desktop map: the map window downloads the published Moldova PMTiles archive and routing graph into the app's `packs/` directory through a shared native installer; both artifacts are streamed, SHA-256 verified and atomically installed, `/map/config` points the page at `/packs/moldova.pmtiles` after install, both servers stream pack ranges, and the route panel uses the downloaded graph.

## [2.1.0] - 2026-11-17
### Added
- [FEATURE] Mobile/desktop map: local turn-by-turn routing panel over `/map/route`, backed by the on-device `native_router` graph cache (no online service or fallback).

## [2.0.1] - 2026-11-17
### Fixed
- [FIX] Registration: the user row is inserted into Postgres before the session is created, so a new account cannot exist only in a replica's memory and be dropped by a background refresh; a failed insert now returns an error instead of a false `201`.

## [2.0.0] - 2026-11-17
### Added
- [FEATURE] Offline map data pipeline and search CLI: `scripts/offline/` builds a versioned region pack (Planetiler/OpenMapTiles PMTiles basemap, `pinpoint-offline-index` SQLite FTS5 search index, Valhalla routing tiles, hashed manifest) and `pinpoint-offline-index` (`offline-build`) builds and verifies the search index.
- [FEATURE] Moldova offline pack: the 220 MB pack (93 MB PMTiles, 6.8 MB search index with 36,913 places, 120 MB Valhalla tar) is published as the non-latest `data-moldova-20261116` data release.
- [FEATURE] Web map foundation: vendored MapLibre GL JS 6.18.0 and PMTiles 4.5.0, a no-CDN `web/map/` module and preview, and the 94 KB ODbL Monaco fixture with a headless smoke test.
- [FEATURE] Web app map: `/map.js` is a thin adapter over the shared MapLibre + PMTiles foundation, with same-origin `/map-assets/*` and `/vendor/*` routes, byte-range fixture serving, visible OSM/OpenMapTiles/ODbL attribution and a headless adapter test. Leaflet was removed from the web app.
- [FEATURE] Offline web search: vendored SQLite WASM 3.54.1 with FTS5, a same-origin `web/map/search.js` API over the M1 `places`/`places_fts` index, the ODbL Bălți/Кишинёв fixture and an HTTP/Chromium smoke test.
- [FEATURE] Offline search UI component with debouncing, keyboard selection and accessible states.
- [FEATURE] Offline app search: `web/app/offline-search.js` uses the installed pack's SQLite FTS5 index through the service worker and falls back to the existing server search when no pack is installed.
- [FEATURE] Web offline packs: a same-origin pack catalog, manifest and SHA-256 verification, OPFS storage, a Range-capable service worker, download/update/delete UI, and a headless OPFS smoke test.
- [FEATURE] Same-origin pack proxy: `/offline/packs/moldova/manifest.json` rewrites file URLs to the server origin and `/offline/packs/moldova/<file>` streams the published release asset with `Range` passthrough, `Accept-Ranges` and CORS, because GitHub release assets send no CORS headers.
- [FEATURE] Route and turn-by-turn UI component with distance/time summary, maneuver banner, Start/Stop and Clear.
- [FEATURE] Local native routing: a Rust A* car router over the OSM extract with road names, 53 maneuvers on the Chișinău → Bălți route (134.1 km / 97.3 min), and a compact `graph.bin` cache (105.7 MiB, 0.265 s load).
- [FEATURE] Offline routing spike: a local-only Valhalla WASM harness, the Chișinău → Bălți route evidence and the web/MapLibre route API contract in `docs/offline/routing-spike.md`.
- [FEATURE] Desktop map window (opt-in `map-webview`): a loopback axum server with HTTP Range serves `web/map/` and `web/vendor/`, and a separate `wry` WebView process opens the same MapLibre page; the egui map stays as the fallback and a system-browser hand-off covers missing WebView2/WebKitGTK runtimes.
- [FEATURE] Android: the shared MapLibre page now runs in a full-screen WebView, served from a loopback-only Axum server with HTTP Range support, a loopback navigation allowlist and a click/share JavaScript bridge.
- [FEATURE] Admin bootstrap: `pinpoint-admin --promote-email <email>` promotes one existing active account to the admin role using `DATABASE_URL`, without creating or seeding a user.
### Changed
- [INFRA] CI gates the offline pipeline with a fixture-based `offline-checks` job (search-index tests, clippy, PowerShell script tests) on relevant PRs, keeps the manual Monaco pack smoke separate and records ADR-0020 for the MapLibre/PMTiles/Valhalla map subsystem.
- [INFRA] `scripts/v2/check.ps1` is the v2 release gate: Rust fmt/clippy/build/test, offline feature tests, the six offline-pipeline tests, native-router tests and every standalone web smoke test.
- [DOCS] `docs/offline/v2-release.md` records the integration, device and deployment checklist.
### Fixed
- [FIX] Offline packs build in a staging work directory, verify there, and only then replace the published five-file pack, so a failed run never publishes a manifest or partial artifacts; downloads and container images are hash/digest pinned and manifests carry publish URLs.
- [FIX] Search hardening: empty/truncated PBF rejection, punctuation-safe FTS queries, importance-weighted ranking and address-only nodes.
- [FIX] Android: the WebView now enables geolocation and requests fine/coarse location and notification permissions at runtime, so the system dialog appears and GPS works; denial shows a visible message instead of silently stopping the location service.
- [FIX] Offline pack fixture: pin `web/app/fixtures/offline-pack/LICENSE.txt` to LF so its 405 bytes and SHA-256 match the manifest on Windows checkouts; CRLF conversion previously made the real Monaco download fail verification.
- [FIX] Web CSP: the offline demo module is now an external same-origin script and `style-src` permits MapLibre's inline control styles, so the real server installs the pack and serves `206` ranges without CSP console errors.
## [1.5.3] - 2026-11-16
### Fixed
- [SECURITY] Account erasure: deleted user ids are tombstoned and filtered from every persist snapshot, so a concurrent background refresh can no longer upsert the account back after `DELETE FROM pinpoint_users` (1.5.2 removed the row, then the post-delete persist re-inserted it from a stale in-memory store).
- [FIX] `load_users` ignores tombstoned ids, so a stale normalized read cannot restore an erased account.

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
### Added
- [FEATURE] Public privacy policy at `/privacy`, linked from web sign-in and the Android About screen.
- [FEATURE] Self-service account deletion from Android and the web: typed `DELETE` confirmation, current-password proof for email accounts, session revocation and a full data cascade.
### Fixed
- [FIX] Android: anonymous sign-in is debounced while a request is in flight (partial #49).

## [1.4.2] - 2026-11-16
### Fixed
- [FIX] Android: a newly installed app version now performs one launch update check before the 24h throttle applies, so an upgrade no longer hides the new release.

## [1.4.1] - 2026-11-16
### Added
- [FEATURE] Android: release builds default to `https://pinpoint-uj4y.onrender.com`; Settings and the sign-in screen can change the server URL, with HTTPS enforcement and a forced sign-out/identity reset on change.

## [1.4.0] - 2026-11-16
### Added
- [FEATURE] Web account panel: edit the display name, change the password, manage active sessions and open the account area from the existing drawer.
- [FEATURE] Web crash capture: uncaught errors stay in memory and are sent only when the user presses **Send report**, with URLs and token-like fields redacted.
- [FEATURE] Web sign-in accepts an authenticator code for accounts with MFA enabled.

### Changed
- [DOCS] Moved 146 non-essential design, SDLC, UML, component, tutorial, project and thesis docs to the [GitHub wiki](https://github.com/Prince-of-Nothing/Pinpoint/wiki) as 150 structured pages. Build/setup/testing/deployment, ADR, security, privacy, OSM policy and API-contract docs remain in `docs/`; cross-links and Map QA were updated.

### Removed
- [INFRA] Removed the `archive/` tree (315 historical files) and its Docker/build ignore entries. The old Go/Python/Kotlin/web stacks remain available in git history and ADR-0007.

### Fixed
- [FIX] Auth: `POST /auth/password/change` now verifies the current password and rejects a missing or wrong value without revoking the session.
- [FIX] Web: anonymous sign-in ignores repeated clicks while a request is in flight (partial #49).

## [1.3.15] - 2026-11-16
### Added
- [FEATURE] Update dialog with the release notes for the new version, a direct **Download APK** button and the asset name/size. The GitHub Releases API supplies the real tag, release page URL, notes and assets; the Atom feed remains a fallback.
- [FEATURE] The updater selects the universal APK asset, so the app downloads the correct file without the user choosing between 32-bit and 64-bit builds.

### Fixed
- [FIX] Release builds are one universal APK containing both `arm64-v8a` and `armeabi-v7a` native libraries. This prevents 64-bit-only devices from accidentally installing the 32-bit asset and reporting a bad package.

## [1.3.14] - 2026-11-16
### Added
- [FEATURE] Read-only service status and discovery: `GET /status` (HTML) and `GET /api/v1/services` (JSON) in the combined server and every split binary. They report the version, service kind, database mode, component path prefixes and sanitized OSM/tile endpoints, with no secrets or user data (ADR-0016).
- [FEATURE] Android share-in restored with a small Java `PinpointActivity` bridge: cold-start and repeat `ACTION_SEND` text are delivered to the existing allowlisted deep-link parser instead of being silently ignored.
- [FEATURE] Android biometric unlock: optional Profile toggle, platform `BiometricPrompt` on API 28+, PIN fallback, persisted opt-in and no biometric data stored.
- [FEATURE] Android background location: user-started, non-exported foreground service with a persistent notification, 15–600 s interval, explicit stop control, background-location/notification permission flow, and publishing through the same Rust session and consent checks.

### Changed
- [INFRA] CI: every pull request now fails unless its body links an issue with `Closes`/`Fixes`/`Resolves`/`Refs #N`; the `skip-issue-link` label is the escape hatch for release/tooling PRs.
- [INFRA] Android APKs are packaged by a Gradle module under `android/` (Java bridge, DEX, service manifest, resources) while cargo-apk builds the Rust `.so`; release workflow zipaligns and signs the Gradle output. Requires JDK 21 for AGP 8.7 (ADR-0017).
- [DOCS] Tracker: every issue now has a native GitHub type, a `PREFIX-n` title ID, one `severity:*` and one `priority:*` label. Adds `docs/ISSUE_TAXONOMY.md`, `scripts/new-issue.ps1`, a task issue template, and prunes the redundant `feature`/`fix`/`docs`/`release`/`go` labels.

## [1.3.13] - 2026-11-15
### Fixed
- [FIX] Updates: launching an older build now checks GitHub at most once a day, shows a banner when a newer release exists, and links to it. The check can be disabled in Profile & settings; the manual About check remains. Adds `prefs.json` persistence (opt-out, dismissed tag, last check) and ADR-0015.

## [1.3.12] - 2026-11-15
### Added
- [FEATURE] Saved places: import a GeoJSON `FeatureCollection` from the Saved screen. Points are validated (finite, in range), non-Point geometries and malformed features are counted, duplicates against existing places and within the batch are skipped, names/notes/categories are preserved, one import is capped at 500 places, and map pins refresh immediately.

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

### Added
- [FEATURE] About → Troubleshooting shows the configured backend URL (userinfo redacted) and the number of pending crash reports; reports marked seen are kept but not counted.
- [INFRA] Docker: `scripts/docker-maintenance.ps1` prunes BuildKit cache and compacts Docker Desktop's WSL data disk. README documents why the VHDX does not shrink by itself after pruning.

### Fixed
- [FIX] Crash diagnostics count only `crash-*.txt` files, matching the pending-report logic.

## [1.3.9] - 2026-11-15
### Added
- [FEATURE] Map: tapping a saved-place pin opens its place sheet (Directions, Set as origin, Save, Copy, Share, map apps) without a network round-trip. The map centres on the bookmark at the current zoom and suppresses the duplicate pin label while it is selected.
- [FIX] Lock screen: the persisted lockout countdown is visually verified on the API 37 emulator (108s → 80s, Unlock disabled).

## [1.3.8] - 2026-11-15
### Fixed
- [SECURITY] PIN lock: the wrong-attempt count and lockout deadline are persisted in `lock.json`, so force-stopping the app no longer resets the retry delay. The remaining lockout is enforced at startup; a correct PIN clears the state; the lock screen repaints the countdown.
- [FIX] Lock state writes stay atomic and fail closed on a corrupt file; tests cover reload persistence, lockout expiry, failure accumulation and the startup deadline.

## [1.3.7] - 2026-11-15
### Added
- [FEATURE] Map: saved places render as blue pins with their names, under friend pins, and survive login/logout resets.
- [FEATURE] Saved places: each bookmark gains **Map** (centre the map there) and **Share** (`geo:` link) actions; the list refreshes map pins immediately after add/remove.

## [1.3.6] - 2026-11-14
### Removed
- [FIX] Android: remove the `ACTION_SEND` text-share target. Repeat shares were silently ignored while Pinpoint was alive because Android delivers them to `onNewIntent`, which the Rust-only `NativeActivity` cannot observe. Share-out (places/kiosk), `pinpoint://` and `geo:` deep links remain. `launchMode` stays `singleTop`; `standard` caused android-activity lifecycle errors and elevated threads. See ADR-0014.

## [1.3.5] - 2026-11-14
### Added
- [FEATURE] Android: `pinpoint://publish` (also `publish-gps`/`share-location`) publishes the current location on launch, waiting for a restored session before it does.
- [FEATURE] Android: `Use GPS` now actively requests a location when no provider has a recent last-known fix (8 s window, GPS → fused → network), then removes the request.

### Fixed
- [FIX] GPS: the publish action re-checks the fix after the active request and reports success in the device log; verified on the API 37 emulator against a local backend (`POST /api/v1/locations/me`).
- [FIX] Android debug builds can opt into screenshots for UI automation via `files/allow_screenshots`; release builds ignore the marker and keep FLAG_SECURE.

## [1.3.4] - 2026-11-14
### Added
- [FEATURE] Android: one-shot GPS. **Use GPS** checks the runtime location permission, asks for it when missing, then publishes the last known GPS or network fix (approximate grants included).
- [FEATURE] Android: share intents. Map links and coordinates shared from Maps, OSM, Apple Maps or chat apps open in Pinpoint; place and kiosk links gain a **Share** action that opens the system share sheet (desktop copies the link).
- [FEATURE] Privacy: optional on-device PIN app lock (Argon2id hash only). It locks on launch and on returning from the background, with a lockout after repeated wrong PINs.
- [FEATURE] Map: pinch-to-zoom on touch screens, accumulated into whole zoom levels.
- [FEATURE] Offline: the current-area pack now caches three zoom levels (out, current, in) instead of one, so the map stays usable when zooming offline.

### Fixed
- [FIX] Android: JNI now targets the live `NativeActivity`, not the Application context, so FLAG_SECURE, launch deep links, runtime permission requests and the share sheet actually run. Shared `ACTION_SEND` text opens the linked location.
- [FIX] Share/deep links: a linked coordinate now survives the first map render (zoom is initialized), so the map actually opens at the shared place. Repeat shares while Pinpoint is already running remain a documented Rust-only limitation.
- [FIX] GPS: only fixes newer than 10 minutes and with accuracy ≤5 km are published; providers are tried gps → fused → network → passive and one failing provider no longer hides the rest.
- [FIX] Lock: an unreadable `lock.json` fails closed, PIN changes use an atomic temp-file write with fsync, and existing Unix lock files are tightened to 0600.
- [FIX] Share parser: accepts map URLs surrounded by prose/trailing punctuation and `destination=` links; shared text can only open locations/kiosks, never `pinpoint://admin`.
- [FIX] Pinch zoom no longer pans with the first finger and no longer builds a zoom backlog at the 2/18 limits.

## [1.3.3] - 2026-11-14
### Added
- [FEATURE] Android: register and route `pinpoint://` and `geo:` launch intents, including kiosk token links and map-centre hand-off.
- [FEATURE] Kiosk: render a scannable QR for `pinpoint://kiosk?token=...` links.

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
### Added
- [FEATURE] Crash reporting: Rust panics and `eframe::run_native` startup errors write a redacted app-private report; the next launch shows an editable dialog with Email/Copy/Discard/Close, and About/Profile expose a manual Report a problem flow.
- [FEATURE] Rolling native log under the app data directory, with 1 MiB rotation, copy and clear actions.
- [FEATURE] Troubleshooting card in About with device/page-size summary, log path, pending report access and an Offline badge on mobile.

### Fixed
- [FIX] Android release: a rejected default backend URL now opens the app with the loopback offline fallback and a visible Offline badge instead of panicking before the UI.
- [FIX] Updates: opening About no longer contacts GitHub automatically; the release check runs only when the user presses Check for updates.
- [FIX] WASM: keep the web stub compiling by stubbing the native URL opener.

## [1.3.1] - 2026-11-14
### Fixed
- [FIX] Android: align the arm64 native library to 16 KB so the APK loads on Android 15+ devices configured with 16 KB pages.

## [1.3.0] - 2026-11-14
### Added
- [FEATURE] Native map proxy: search, reverse geocoding and routing now call the Pinpoint backend with map-centre bias, stops, avoid classes, alternatives and capability gating.
- [FEATURE] Native route planner: place-based A/B, stops, avoid classes, swap, car/walk/bike, alternatives, step list, route sharing and KML/GeoJSON export.
- [FEATURE] Per-friend sharing sheet: existing-share lookup, enable/pause, precision, duration presets, incoming status and revoke; accepted friends are listed with Sharing/Remove actions.
- [FEATURE] Native route following: locate/self marker, 1 Hz fix polling, next-stop advancement and exit navigation.
- [FIX] Mobile locate no longer publishes a location; the publish sheet is reachable from the drawer and the drawer now has a refresh action.
- [FEATURE] Account lifecycle: anonymous sign-in, recovery code/recovery, keychain-backed session resume, active-session list/revoke and sign out everywhere.
- [FEATURE] Profile utilities: PII-free diagnostics report and map label/icon size sliders.
- [FEATURE] Admin console parity: overview counters, user search/role/active/delete, audit log and diagnostics triage; accepts `admin` and `administrator` roles.
- [FEATURE] ArtCraft-inspired mobile Tools sheet: colored tool tiles for map, friends, sharing, saved, trips, emergency, profile, updates, admin, kiosk and password, plus publish/refresh actions.
- [FEATURE] About & updates screen: version/build identity, user-initiated GitHub release check, semver comparison, release notes and release-page hand-off.
- [INFRA] Release workflow: `v*` tags build signed arm64/armv7 APKs, verify their certificates and create a GitHub release with the source archives.
- [FEATURE] mobile: Port webapp Kiosk check-in mode & Admin console to Android app and eframe UI, with deep links `pinpoint://kiosk?token=...` and `pinpoint://admin`.
- [FEATURE] Android APK: cargo-apk 0.10 build with NativeActivity/`android_main`, eframe `android-native-activity`, API 35 manifest metadata and launcher icons; runs on the API 37 x86_64 emulator.
- [FEATURE] Mobile map-first shell: web-loyal full-bleed dark map with floating search, zoom/locate/menu controls, bottom drawer, publish/place sheets, touch-sized controls, compact login/register forms, live tiles and scrollable locations.
- [FEATURE] Mobile map app polish: clean light OSM map by default with a light/dark toggle, category chips, bottom tab bar (Map/Friends/Share/Saved/Me), and a route polyline with A/B markers.
- [FEATURE] On-device tile cache/prefetch through `/map/tiles` under the Android app data dir.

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
### Added
- [FEATURE] **Headless Alice/Bob demo clients**: `pinpoint-demo-client` signs in
  through the API and publishes locations on an interval, so the demo runs the
  two accounts as real client containers (`docker compose --profile demo up
  alice bob`) instead of server-side seed rows. Adds an explicit exact-host
  `PINPOINT_ALLOW_PLAINTEXT_HOSTS` opt-in for internal container DNS; HTTPS
  remains the default.
- [FEATURE] **Diagnostics and audit split ports**: `pinpoint-diag` on 8005
  ingests PII-free, user-initiated reports (category + message + public
  handle only), and `pinpoint-admin` on 8006 serves the role-gated admin API.
  Migration 15 adds `pinpoint_diagnostic_reports`, append-only
  `pinpoint_admin_audit` and `users.created_at`; the admin console now has
  real Diagnostics (triage) and Audit modules instead of placeholders.
- [FEATURE] **Generated public usernames and private profiles**: every account
  gets a stable handle such as `calm-otter-42`; friends add each other by exact
  username, pending requests show handles only, and real names/emails are
  revealed to accepted friends. Numeric user IDs are no longer walkable and
  free-text user search is admin-only.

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
### Added
- [FEATURE] **Export and hand-off to other maps**: place/route links for
  Google Maps and Organic Maps, Magic Earth `magicearth://` links
  (destination-only; multi-stop falls back to KML), plus KML and GeoJSON
  exports alongside GPX. All are user-initiated; no third-party scripts or
  tracking.
- [FEATURE] **Saved-place filters**: category chips derived from saved places
  (All / cafe / pharmacy / …) with a category badge per row.
- [FEATURE] **Per-account route history**: the last 20 routes (origin,
  destination, stops, mode, distance/time) are stored on-device under
  `pinpoint.v1.<userId>.routes`; click to reopen, clear separately from
  places. Route result lists use a delegated click handler so a fresh search
  result cannot lose its listener.
- [FEATURE] **Route panel drag/collapse**: drag the handle to reposition on
  desktop, or collapse to a compact summary; the map stays visible.
- [FEATURE] **Live next-stop ETA**: during Navigate, the next stop advances
  when within 60 m, completed nodes mark as done, and the remaining
  distance/time is recalculated from the current fix.
- [FEATURE] **Map appearance settings**: label size (10–18 px) and icon size
  (18–40 px) sliders, persisted on the device; pins, labels, tooltips and
  route markers follow the setting.
- [FEATURE] **Route progress and next-stop ETA**: A → numbered stops → B
  progress bar, next stop highlighted, and per-leg distance/time from OSRM
  (`legs` in the route JSON); route sharing copies a summary or uses the Web
  Share API, with GPX export as the fallback.
- [FEATURE] **Route options**: multi-stop routing (add stops by clicking the
  map, numbered markers, remove), GPX 1.1 export from the route panel, and
  avoid-motorway/toll/ferry controls. Avoid needs a self-hosted OSRM profile;
  `/map/capabilities` reports `avoid` and the UI disables the controls when
  the public demo cannot honour them.
- [FEATURE] **Per-friend sharing controls**: every accepted friend gets a
  “Sharing” sheet with an on/off switch, precision (`exact` / `approximate` /
  `city_only`) and duration presets (1 h, 8 h, 24 h, 7 days, until turned
  off); creating is an upsert per friendship+direction, and “Stop sharing”
  takes effect immediately.
- [FEATURE] **Modular admin console**: role-gated Admin tab in the web client
  with a module registry (Overview, Users, Diagnostics/Audit placeholders),
  `/api/v1/admin/overview|users|users/:id`, safe purge that revokes sessions
  and cascades friendships/shares/locations/check-ins/emergencies, and
  self-demotion/self-deletion guards. Extension guide:
  `docs/admin-console.md`.
- [FEATURE] **Web place search and A→B routing**: same-origin
  `/map/search`, `/map/reverse`, `/map/route` proxies over `src/osm.rs`
  (validation, LRU cache, 2-permit route semaphore, `alternatives=true`),
  with OSRM foot/bike profiles enabled only when
  `PINPOINT_OSRM_FOOT_URL` / `PINPOINT_OSRM_BIKE_URL` are configured
  (`/map/capabilities` reports what is available).
- [FEATURE] **Map-first web UI with locally vendored Leaflet 1.9.4**
  (BSD-2, served from `/vendor/`, no CDN): full-viewport map, dark tile
  treatment, friend pins, place sheet, route panel with alternatives and
  step list, scale bar and ODbL attribution.
- [FEATURE] **Search UX**: submit-on-Enter by default (Nominatim policy),
  opt-in 300 ms autocomplete with `PINPOINT_SEARCH_AUTOCOMPLETE=1` for a
  self-hosted Nominatim, category chips, distance-sorted results,
  “What’s here?” reverse geocoding on map click.
- [FEATURE] **Saved places and recent places** on-device, scoped per account
  (`pinpoint.v1.<userId>.savedPlaces|recents`), with clear-saved and
  clear-history actions.
- [FEATURE] **Locate me** (explicit button, browser permission only) and
  route follow mode using `watchPosition` (preview, no voice).
### Fixed
- [FIX] **Share expiry used a hardcoded seed date** (`2026-11-08`), so a share
  created for 1 hour never expired in the demo. Expiry now parses RFC 3339
  and compares against the real UTC clock; `duration_hours=0` means “until
  turned off”.
- [FIX] **Admin user list could be stale on a replica** started before new
  accounts were created elsewhere: `/api/v1/admin/overview` and
  `/api/v1/admin/users` refresh from Postgres before reading and label the
  view “all accounts, including anonymous and never-signed-in users”.
- [FIX] **User management was open to any signed-in account** (critical): the
  existing list/create/update/delete user endpoints did not check for an
  admin role, so a resident could raise their own role or delete accounts.
  They now require `admin`/`administrator`; self-role/active changes are
  refused and `/users/search` requires a session.
- [FIX] **Navigation Start failed when geolocation was blocked**: “Navigate”
  now always enters a route-preview banner (distance/time + first step) even
  without GPS, shows a precise blocked/unavailable/timeout message with an
  “Enable location” retry, and keeps the route drawn. Exit stops the watch and
  removes the self marker.
- [FIX] **No “you are here” marker after locating**: the locate button only
  flew the map to the GPS fix. It now draws a pulsing “You” marker plus a
  dashed accuracy circle (also updated during route follow mode) and clears
  it on logout.
- [FIX] **Cross-account saved-place flash**: switching accounts without a
  reload could briefly show the previous account’s saved places; the drawer
  is cleared on logout and re-rendered from the current account’s keys.
- [FIX] **Search/route coordinates in server logs**: `converge` now logs the
  path only (`loggable_uri`), so queries and coordinates never reach stderr.
### Security
- [SECURITY] Map endpoints accept no session/friend data, are cached by
  query/coords only, and redact query strings from logs.

## [1.0.0] - 2026-11-13
### Added
- Client platforms track (`docs/client-platforms.md`): Windows/Linux/macOS
  desktop via `src/main.rs` (`--help`, `$PINPOINT_BACKEND`, per-platform
  defaults in `platform.rs`), Linux `.deb`/`.desktop` + macOS `.app`
  metadata (`Cargo.toml`, `packaging/`), Android `cargo-apk` scaffold
  (`android/` incl. `network_security_config.xml`), iOS `cargo-xcodebuild`
  scaffold (`ios/Info.plist`), and a Rust/WASM web entry (`web/`,
  `src/bin/pinpoint-web.rs` via Trunk). Status is scaffolding-only for
  mobile/web — GUI verification needs NDK/Xcode/wasm toolchains or CI
  matrices on those OSes.
- OSM map parity (web + Android + Rust desktop): interactive Slippy web map
  with CARTO/Wikimedia layers, Nominatim search/reverse, OSRM routing
  (driving/foot/bike + GPX), Overpass POI browse (9 categories), on-device
  bookmarks (GeoJSON export); Android MapLibre with 3 OpenFreeMap styles,
  offline packs, Nominatim/OSRM/Overpass screens, DataStore bookmarks;
  Rust desktop OSM hand-off links fixed (OSM/directions/Organic Maps + ODbL credit)
- Full SDLC documentation set (`docs/sdlc/00-16`): BRD, FR/NFR/TRS, OSM
  integration guide (ODbL, Nominatim/OSRM/Overpass policies, self-hosting),
  architecture, security/privacy, QA, deployment, risks, traceability
- UML diagrams 12–15: map search/places, routing/navigation, offline/
  bookmarks, web Slippy engine (Mermaid, with FR traceability)
- Automatic QA: `scripts/qa.sh` + `scripts/qa.ps1` (tile policy, attribution,
  CSP sync, SW SHELL, Mermaid, notices) + CI `map-qa` job
- Rust desktop client (`pinpoint-desktop`, root crate): eframe/egui UI with
  stateful login/register/logout/password-change, `reqwest` API client bound to
  the server contract (session cookie + `X-CSRF-Token` double-submit), transport
  policy requiring HTTPS off-loopback (ADR-0006), and unit + API-contract tests
  (`tests/contract.rs`) covering fail-closed login/logout and CSRF placement
- CI `rust` job: `cargo fmt --check`, `clippy -D warnings`, locked build/test,
  and a `cargo-audit` dependency vulnerability audit
- CI `release` job (`windows-latest`): builds the `--release` binary, packages it
  into `pinpoint-desktop.zip`, and uploads it as a GitHub Actions artifact
- `docs/DEPLOYMENT.md` §4 Rust Desktop Deployment: build, run flags, ADR-0006
  transport policy, verified distributable artifact path, and demo credentials
- Kotlin/Jetpack Compose Android app scaffold (`mobile/`) — planned next
- `weba` admin console and `webk` kiosk check-in clients — planned
- Project governance docs: CONTRIBUTING, CODE_OF_CONDUCT, docs/{PROJECT, ROADMAP,
  ARCHITECTURE, SECURITY, PRIVACY, TESTING, DEPLOYMENT, GLOSSARY}, LICENSE template
- OS keychain integration (`src/security/keychain.rs`): unified `Keychain`
  trait with `OsKeychain` (Windows Credential Manager / macOS Keychain /
  Linux Secret Service via the `keyring` crate) and `FileKeychain`
  fallback. `KeyManager` now persists its active key through
  `Keychain::load_or_generate`; `PinpointApp::new` opens the
  best-available keychain via `keychain::open_default`. Closes the
  "OS keychain for bookmark keys" hardening item.
- Spiral execution plan (`docs/sdlc/17-…`): model statement, turns S0–S6
  (Foundation → OSM parity → Security → Reliability → Multiplatform/mobile →
  Verification → Deployment/report), four stages per turn (goal elaboration,
  risk analysis & prototyping, interim version, next-turn planning), exit
  criteria, pros/cons + mitigations, and the critical path to completion.
- Interactive Slippy tile canvas (`src/map.rs`, `src/tilepacks.rs`,
  `src/ui/map.rs`): Web Mercator projection (`latlon_to_world_px` /
  `world_px_to_latlon`), drag-to-pan, scroll/`+`/`-` zoom (`z2..=z18`),
  on-disk PNG tile texture rendering from `~/.pinpoint/tiles/{z}/{x}/{y}.png`,
  in-app **"Download current area pack"** button with multi-source ODbL
  fallback (CARTO → Wikimedia → CARTO Voyager), and clickable ODbL
  `https://www.openstreetmap.org/copyright` attribution.
- E2E location encryption + OS keychain publish wiring (`src/app.rs`):
  derives per-user `e2e_location_key` on login/register, persists it in the
  OS keychain, encrypts published locations with AES-256-GCM before sending,
  and wipes key material on logout.
- Real GPS publish + dual mobile apps (`src/platform.rs`, `src/mobile/mod.rs`,
  `mobile/`, `android/`, `ios/`): `EnvOrFileGpsProvider` (`PINPOINT_GPS_FIX`
  or `gps_fix.json`), **"📍 Use GPS"** button on the Map screen, `geo:` and
  `pinpoint://` mobile deep-link parser, `[package.metadata.android]` for
  `cargo-apk`, and the clean Kotlin/Jetpack Compose Android app in `mobile/`
  alongside the Rust mobile client.
- Bookmarks GeoJSON export/import (`src/bookmarks.rs`, `src/ui/bookmarks.rs`):
  RFC 7946 `FeatureCollection` export/import with fail-closed coordinate
  validation and one-click clipboard copy.
- Component documentation for **all architectures** (`docs/components/`):
  01 Go backend · 02 Python/FastAPI backend · 03 Rust/Axum backend ·
  04 Rust multiplatform client · 05 Kotlin Android app · 06 archived vanilla-JS
  web client — each standalone with stack, module map, API surface, data model,
  security controls, build/run/test, deployment, and cross-component relations.
- Competitive & similar-app analysis (`docs/components/07-competitive-analysis.md`):
  Google Maps LS · Apple Find My · Life360 · Glympse · WhatsApp/Telegram Live
  Location · Strava Beacon · Organic Maps · OsmAnd — feature matrix, consent/
  privacy model comparison, architecture patterns, gaps, and prioritised P1–P3
  recommendations (temporary share links, real-time streaming, battery-aware
  sampling, E2E bookmark sync). Referenced from `docs/sdlc/00-overview.md` and
  `docs/PRIVACY.md`; ROADMAP updated with the P2/P3 items.
- Dual authentication model (ADR-0009, **Accepted (partial)** +
  `docs/security/dual-auth-model.md`): anonymous device-bound accounts
  (no PII; one-time recovery code) alongside identity-linked accounts
  (email/OAuth/passkey), with an upgrade path and Sybil/abuse controls.
  Phases 1–2 implemented; OAuth/passkey/magic-link/link endpoints pending.
- **Session management decision + spec** (`docs/security/session-management.md`,
  ADR-0012): opaque 256-bit server-side sessions (`pinpoint_sessions`) shared
  across services, `HttpOnly; SameSite=Lax` cookie + session-bound CSRF
  double-submit, sliding idle timeout, immediate revocation on
  logout/logout-all/password-change/per-session revoke, `mfa_pending` gate,
  split-service sharing and in-memory fallback. The JWT + rotating-refresh
  design of ADR-0003 is superseded for transport (ADR-0012 keeps the password
  decision).
- **Authentication mechanisms reference** (`docs/security/auth-mechanisms.md`):
  TOTP (RFC 6238, HMAC-SHA256, ±1 step, replay-safe), OAuth2/OIDC + PKCE
  primitives, passkeys/magic-link designs, anonymous recovery codes, lockout
  and rate limiting, CSRF, audit, scraping detection, request signing, and a
  per-mechanism implementation-status table (TOTP + OAuth primitives
  implemented; passkeys/magic links/password reset pending).
- Auth/session **handlers landed**: `User` gains `auth_method` /
  `public_key` / `recovery_code_hash` / `identity_subject`; migration 14 adds
  the columns and `pinpoint_sessions`. The mock tokens are gone: login/register
  create a real session (HttpOnly cookie + CSRF), logout revokes it, password
  change revokes all sessions, and `session_auth` middleware validates the
  cookie + `X-CSRF-Token` on every request.
- **Session device management**: `GET /api/v1/auth/sessions` (8-hex prefix +
  `current` flag, full id never exposed), `DELETE /api/v1/auth/sessions/:id`
  (own sessions only, CSRF-protected), `POST /api/v1/auth/logout-all`; sliding
  `last_activity`, configurable idle timeout (`PINPOINT_SESSION_IDLE_MINUTES`,
  default 12 h demo), expired sessions deleted on use.
- **Anonymous accounts** (`POST /api/v1/auth/anonymous`,
  `/auth/anonymous/recover`): device-bound account with no PII, one-time
  160-bit recovery code shown once (SHA-256 stored, rotated on every
  recovery), same session/CSRF machinery; web UI adds "Continue anonymously",
  a recovery-code panel and a "Recover with code" form.
- **Web UI** (`web/app/`, served at `/`): login/register, anonymous sign-in,
  Slippy map via the server `/map/tiles` proxy, publish location, friends,
  shares, active-sessions card with revoke/sign-out-everywhere; CSP +
  security headers; ODbL attribution. Plain HTML/CSS/JS, no third-party
  scripts, no IP geolocation.
- **Tile proxy fix**: `tile.openstreetmap.de` (FOSSGIS) is the readable demo
  default with Wikimedia/CARTO fallbacks, an accepted User-Agent, one retry for
  rate-limited bursts, and a source-aware cache. Fixed a latent cache-key bug
  (`u8` truncated x/y at z ≥ 9 and could serve the wrong tile). `/map/tiles`
  returns 200 without a watermark; production self-hosts (ADR-0011).
- **Local-only web assets**: local `/favicon.svg` (no favicon service), CSP
  tightened to `style-src 'self'` and explicit `font-src 'self'` (the UI uses
  `system-ui`, so no font request is made at all), and `tests/assets.rs`
  guards against Google Fonts/CDN URLs or absolute subresources in the shipped
  HTML/CSS/JS.
- **Desktop tile packs via the backend**: `tilepacks::download_pack` now
  prefers `<backend>/map/tiles/{z}/{x}/{y}` before `PINPOINT_TILE_URL` and the
  public fallbacks, so desktop clients do not call a CDN directly when a
  Pinpoint server is configured.
- ADR-0009 status → **Accepted (partial)**; traceability matrix (15) rebuilt
  against the current Rust/Kotlin tree with FR-23…FR-30 auth/session/E2E/
  GPS/dual-mobile rows.
- **Database design** (`docs/database/schema.md`, ADR-0010, reference DDL
  `db/schema/00-target.sql`): normalized domain-owned tables (auth/social/
  location/audit), no single JSONB source of truth, identity columns instead
  of a counters table, application-level AES-256-GCM column encryption with
  `v1:` format + blind indexes (`email_hash`), one-way hashes for
  passwords/session ids/CSRF/recovery, per-service least-privilege roles, and an
  additive-modularity rulebook. Migration path documented (backfill →
  encrypt → retire `pinpoint_state`/`pinpoint_counters`).
- **Self-hosted OSM services** (ADR-0011, `docs/maps/self-hosted-osm.md`):
  `PINPOINT_NOMINATIM_URL`, `PINPOINT_OSRM_URL`, `PINPOINT_OVERPASS_URL`,
  `PINPOINT_TILE_URL` make every OSM endpoint self-host-first; public
  endpoints are demo fallbacks only. ODbL attribution stays mandatory
  (`openstreetmap.org/copyright` + `X-Data-Attribution`). Added `.env.example`
  with the OSM + security variables.
- **OSM parity quick wins** (`docs/maps/osm-feature-parity.md`): POI result
  list with opening hours/phone/website + Save/OSM buttons, full route-steps
  display, **GPX 1.1 export** for routes (`src/osm.rs::export_route_gpx`),
  and a Save button on search results.
### Fixed
- [FIX] **CSRF lost after reload** (`web/app/app.js`, `auth_handlers::me`): a
  reloaded page kept the `HttpOnly` session cookie but had no CSRF token, so
  the first publish/revoke returned `403 CSRF_FAILED`. `GET /auth/me` now
  returns `X-CSRF-Token` and the client re-arms it from any response.
- [FIX] **Session ids stored in plaintext** (`state/sessions.rs`): a database dump
  could have been replayed as cookies. Sessions are now persisted/kept as
  SHA-256 hashes; the raw 256-bit value exists only in the cookie.
- [FIX] **Tile cache key truncation** (`src/server/mod.rs`): `(u8,u8,u8)` wrapped
  x/y at z ≥ 9 and could serve a neighbouring tile; the key is now
  `(u32,u32,u32)` and cache hits report their `X-Tile-Source`.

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
### Added
- Client-side redundancy: `src/security/circuit_breaker.rs` (per-backend
  circuit breaker with Closed/HalfOpen/Open states), `src/backend/health.rs`
  (active health monitoring of backend URLs), `src/backend/failover.rs`
  (FailoverBackend wrapping multiple REST backends with automatic failover,
  circuit breakers, and exponential backoff retry), `FailoverV1`
  `BackendKind` + `PINPOINT_FAILOVER_URLS` env support
- Server reliability: `/health` verifies Postgres connectivity (returns
  `degraded` when DB unreachable); new `GET /api/v1/sync-status` endpoint
  reports replication freshness (`last_persist_at`, `last_persist_age_secs`,
  `fresh`) for monitoring replica health
- Client offline resilience: `PendingMutation` queue in `PinpointApp` — all
  mutation methods queue locally when all backends are unavailable;
  `sync_pending_mutations()` auto-replays queued mutations when connectivity
  returns; `pending_mutation_count()` / `pending_mutation_descriptions()`
  exposed for UI; offline mode auto-engaged on failure
- Map tile redundancy: `src/server/mod.rs` `map_handlers::tile` now tries
  multiple ODbL-compliant sources in order (CARTO with key → Wikimedia →
  OpenFreeMap) instead of failing closed at 502 when CARTO_API_KEY is missing.
  `X-Tile-Source` header reports which source served the tile. Attribution
  endpoint lists all configured sources.
- E2E encryption: `src/security/e2e.rs` provides AES-256-GCM end-to-end
  encryption for location data with PBKDF2-derived per-user keys. Location
  payloads are encrypted client-side before being sent to the server; the
  server stores ciphertext only. `derive_location_key`, `encrypt_location`,
  `decrypt_location` exported from `src/security/mod.rs`. `pbkdf2` made public
  in `src/security/password.rs`.

## [0.3.0] - 2026-10-13
### Added
- Docker deployment: `docker-compose.yml`, multi-stage `backend/Dockerfile` (non-root,
  healthcheck), `web/Dockerfile` + `web/nginx.conf` (SPA + `/api` reverse proxy)
- Idempotent demo seeding (`SEED_DEMO_DATA`): admin (forced password change), Alice & Bob
  with mutual shares and Paris locations
- Static file serving from the Go binary when `WEB_ROOT` is set (single-container option)
- `COOKIE_INSECURE` dev flag; `.env.example` documenting all settings
- Web SPA v1: login/CSRF flow, OSM map with friend pins, freshness/stale badges, precision
  badges, navigation export, location publishing, friend requests, directional share
  management, admin provisioning, forced-password-change UX

### Changed
- Mobile client decision: Flutter → **Kotlin (Android-first)** due to no macOS/iPhone
  development hardware; Android emulator covers the full test loop

## [0.2.0]
### Added
- Full Go backend feature parity: JWT + session auth, bcrypt, CSRF double-submit,
  rate limiting, lock/unlock, must-change-password gate
- Authorization + security test suite (`go test ./...` green, incl. IDOR fail-closed cases)

### Removed
- Entire legacy Python/FastAPI backend (refactor complete; no `.py` files remain)

## [0.1.0]
### Added
- Initial Python/FastAPI prototype (superseded by 0.2.0)
- Core domain model: users, friendships, directional share permissions, current location
