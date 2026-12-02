# Pinpoint presenter Q&A — security, privacy, accessibility, unfinished work

Fifteen likely audience questions, answered only from the repository's review and security docs. Answers describe the v2.6.1 midterm build unless they say otherwise; the later publish-readiness review is cited where it records a fix on Beta, but that review did not re-test the running stack. Deferred and partial items are labelled as such. No dates are promised.

---

## 1. If I accept someone as a friend, can they see my location? What if they modify the client?

"No. Friendship is a prerequisite, not consent: the server returns a coordinate only when there is an accepted friendship, a share owned by the location owner, `is_active`, a direction other than `from_friend`, a known precision and an unexpired `expires_at`. Precision rounding is applied server-side on every read, so a modified client cannot widen it, and `tests/location_consent.rs` pins the friendship-only case, exact precision and ownership. (docs/midterm2/Q-and-A.md; docs/midterm2/reviews/report-security-factcheck.md)"

## 2. If I pause or revoke a share while the other person is looking, is there a grace period? And what does an emergency alert do?

"There is no grace period or cached coordinate: the next read recomputes `is_active` and `expires_at` and returns nothing, and pause preserves the original expiry and precision. One consent edge is documented: starting an emergency alert reactivates the owner's existing shares, including paused ones (deleted shares stay gone), and the UI says alerts are visible to every accepted friend; a stricter per-share confirmation is not implemented. The v2.6.1 fact-check also found the emergency activation updates memory but not the share and location rows, so the next Postgres refresh can reload the old paused state — the activation is transient, not durable. (docs/midterm2/Q-and-A.md; docs/midterm2/reviews/report-security-factcheck.md)"

## 3. Are session cookies and transport locked down?

"In the audited v2.6.1 deployment the session cookie was `HttpOnly` and `SameSite=Lax` but had no `Secure` flag and no `__Host-` prefix, and the site sent no HSTS; HTML and static assets had a strong CSP, but JSON API responses carried none of that header set. There was no general per-IP limiter — the only auth throttle found was the five-failure login lockout. The publish-readiness review records `Secure` (except loopback), HSTS at the gateway and `limit_req` for auth and diagnostics as fixed on Beta, but that is a code/config review, not a live re-audit. Treat the v2.6.1 findings as pre-production hardening gaps. (docs/midterm2/reviews/live-security-a11y.md; docs/midterm2/reviews/report-security-factcheck.md; docs/security/threat-model-publish-readiness.md)"

## 4. Are my locations end-to-end encrypted?

"No. The server stores the latest location and the owner-only trail in plaintext so it can enforce shares and precision on every read, and note photos are also not end-to-end encrypted and not encrypted at rest in the current runtime, so a database operator or backup can read them. ADR-0010's application-level AES-256-GCM is an accepted design target, not implemented, and the unused client-side location cipher was removed. Do not describe server-delivered locations as E2E. (docs/PRIVACY.md; docs/security/e2e-mfa-design.md; docs/midterm2/Q-and-A.md)"

## 5. Where are keys stored on the device, and is the fallback safe?

"Normally in the OS keychain (`OsKeychain`: Windows Credential Manager, macOS Keychain, Linux Secret Service). When that is unavailable and an app-data directory is writable, `FileKeychain` writes a 256-bit `master.key` into the same directory as the encrypted entries, so anyone who can read the app-data folder gets both and the encryption is decorative. The follow-up plan is to hold the key in Android Keystore or Windows DPAPI and fail closed when neither is available, but that plan is explicitly not implemented. (docs/security/keychain-master-key-plan.md; docs/security/threat-model-publish-readiness.md)"

## 6. How do account recovery and MFA actually hold up?

"Email accounts have no email-verification flow and no self-service password reset; an administrator can issue a temporary password, which forces a change and is audit-logged. Anonymous accounts get a one-time recovery code that rotates on use, but without the code (and the device key) the account is unrecoverable by design. TOTP is implemented with a login gate and a replay guard, but there are no TOTP recovery codes, web enrolment is not built, and admin is not forced to enrol; OAuth, passkeys and magic links are not wired. (docs/midterm2/Q-and-A.md; docs/security/auth-mechanisms.md; docs/security/dual-auth-model.md)"

## 7. What do you log about me — location, IP, audit trails?

"Audit events record actor, action and outcome, and never coordinates, passwords, session ids, CSRF tokens or recovery codes; admin actions also land in a queryable audit table. Raw IP addresses are not stored: rate limiting uses a per-process keyed HMAC of the client address, and the counters expire with the window. Diagnostics are pseudonymous rather than literally PII-free — they attach the reporter's numeric id and public handle when signed in, but no email, IP, coordinates or device id. The admin audit API only exposes reads, but account erasure deletes or anonymises audit rows where the erased user was the actor, so 'append-only' is true through the API, not for erasure. (docs/security/auth-mechanisms.md; docs/PRIVACY.md; docs/midterm2/reviews/report-security-factcheck.md)"

## 8. Which third parties receive my data — OSM, basemap providers?

"Search sends only the query plus a fixed Moldova viewbox; routing sends the two endpoints; reverse geocoding sends the tapped point. A user-initiated 'Navigate to friend' uses the friend's received coordinates as the route destination, so those coordinates do reach OSRM and the server's `/map/route` proxy, but share reads, search and background refresh do not send friend coordinates. The online basemap is opt-in, and its providers (OpenFreeMap, EOX satellite, AWS terrain) see the requester's IP and the tile coordinates on screen, never account data, friend pins, shares, notes or published locations; the CSP admits only those hosts. Production is supposed to self-host Nominatim and OSRM, with the public endpoints as demo defaults only. (docs/PRIVACY.md; docs/midterm2/reviews/report-security-factcheck.md; docs/goals/maps.md)"

## 9. Is the offline pack integrity-protected? Could someone tamper with it?

"The client verifies a SHA-256 hash for each pack file, so corruption or a swapped file is detected against the manifest. But the manifest/catalog is unsigned and its hashes come from the same catalog, so a compromised catalog can substitute a different pack; an Ed25519-signed manifest with a pinned key is explicitly deferred. Pack data is parsed by native code, which is why the missing signature is treated as a real supply-chain finding rather than a cosmetic one. (docs/security/threat-model-publish-readiness.md; docs/midterm2/Q-and-A.md)"

## 10. Does offline mode actually work end to end? What breaks?

"With the Moldova pack in OPFS, the map and local place search work with the network genuinely cut, including through the app's own search wrapper. A cold offline reload does not: the service worker serves the shell, but `/api/v1/auth/me` is deliberately not cached, so the app shows Sign in and the signed-in map is unreachable; the demo must stay on the already-loaded tab. Offline web routing is not implemented — Directions always calls the online `/map/route` — and the web install still downloads the 220 MB pack, including a 120 MB Valhalla tar the web client does not use, while the button says 139 MB. (docs/midterm2/reviews/offline.md; docs/midterm2/Demo-Script.md)"

## 11. How accessible is the app, and how did you test it?

"Lighthouse scored the login page 100/100 for accessibility on mobile and desktop, with all 13 weighted audits passing, including contrast, labels, target size and viewport. That is automated coverage of one page: the audit explicitly did not do a real screen-reader or keyboard-only pass, so broader accessibility is unverified. One concrete gap in the native client is that the Today screen is hardcoded English and bypasses the i18n registry, so switching language leaves it in English; the hidden delete-account password field is also not inside a form, a Chrome advisory. (docs/midterm2/reviews/live-security-a11y.md; docs/midterm2/reviews/native-today.md)"

## 12. How mature are the native clients compared with the web app?

"The web client is the reference path; desktop and Android share the Rust core and egui UI, and the v2.6.1 APK is a real signed artifact (v2/v3, arm64-v8a and armeabi-v7a). Native Today is behind: every Today action discards its error, the note composer clears before the POST succeeds, lists silently truncate to the newest 24, there is no photo picker or photo view, and the private trail is always drawn with no visibility toggle. The repository also has no genuine native screenshot path — `--screenshot` writes a synthetic gradient, not the UI — so native visual evidence is weaker than the web evidence. (docs/midterm2/reviews/native-today.md; docs/midterm2/reviews/artifact.md)"

## 13. Can I self-host it? What does that require?

"The repo ships a Docker stack with the gateway, split services and Postgres, and the map, search and routing endpoints are configurable. Production is expected to self-host Nominatim and OSRM; the public Nominatim/OSRM endpoints in the code are demo defaults only, per the OSM policy. TLS is terminated at the gateway, and admin and diagnostics are meant to stay off host ports and behind the private network. It is operator work, not a one-click install: promoting the first admin needs `DATABASE_URL` and the `pinpoint-admin` CLI, not an HTTP bootstrap. (docs/goals/maps.md; docs/security/threat-model-publish-readiness.md; docs/midterm2/Demo-Script.md)"

## 14. Is this production-ready? What is the biggest risk?

"No — it is a verified demonstration/small-group build, not a production service. The biggest structural risk is the demo-scale convergence model and hard Postgres dependency: if `DATABASE_URL` is set but the connection fails, startup logs a warning and falls back to in-memory (`data is not persisted`) instead of failing closed. Sensitive columns, including locations and note photos, are plaintext at rest, and there is no load test, external penetration test or DAST/fuzzing. The consent core is the strongest part and is server-enforced; I would not put real sensitive location data on this deployment without the ops and security work. (docs/midterm2/Q-and-A.md; docs/security/threat-model-publish-readiness.md)"

## 15. Which demo features are unfinished or not demo-ready?

"The admin console has no seeded admin and no HTTP bootstrap; the live walkthrough was blocked without a promoted account and deployment database, and the Users table holds real emails, so it should not be projected. The native client has no photo picker, so photos are a web-only path; offline web Directions are not built, and a cold offline reload lands on Sign in. Anonymous accounts are explicitly discouraged on the multi-replica deployment because they can collide or expire immediately, and MFA can be used at login but cannot be enrolled in the web UI. (docs/midterm2/Q-and-A.md; docs/midterm2/Demo-Script.md; docs/midterm2/reviews/offline.md; docs/midterm2/Checklist.md)"

---

## Sources

The task brief's folder names map to this checkout as follows:

- `reviews/` → `docs/midterm2/reviews/` (all 9 files; the ones cited here are `live-security-a11y.md`, `report-security-factcheck.md`, `offline.md`, `native-today.md` and `artifact.md`).
- `security/` → `docs/security/` (all files; the ones cited here are `threat-model-publish-readiness.md`, `keychain-master-key-plan.md`, `auth-mechanisms.md`, `dual-auth-model.md` and `e2e-mfa-design.md`).
- `security-reviews/` → `docs/midterm2/reviews/report-security-factcheck.md`, `docs/midterm2/reviews/live-security-a11y.md` and `docs/security/threat-model-publish-readiness.md`.
- `sprint-plans/` → `docs/goals/maps.md`, `docs/midterm2/Checklist.md` and `docs/midterm2/Demo-Script.md`.

`docs/PRIVACY.md` and `docs/midterm2/Q-and-A.md` were also used for existing privacy claims and tone. No other sources were used.
