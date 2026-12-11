# Pinpoint - Why the Stack Is Built This Way

**Project:** Pinpoint - privacy-first location sharing for trusted friends  
**Version:** 3.0.1  
**Date:** 2 December 2026  
**Author:** Pleșu Dinu  
**Sources:** the architecture decision records (ADRs) in `docs/adr/`, the release
notes and the checks run on 2 December 2026

---

## Summary

Pinpoint is built around one rule: friendship is not consent. Each major choice
below follows from that rule or from the constraint that one developer must keep
three client surfaces and a server consistent. For every choice the document
states the problem, the decision, the alternative that was rejected and the cost
accepted. The last two chapters state what was verified on 2 December 2026 and
what is still open, so that the stack is not presented as more secure than it is.

## 1. Guiding principles

- **Server-side enforcement.** Every read and write is authorized again on the
  server; a modified client cannot widen its access.
- **Fail closed.** Expired, paused, revoked and unknown states return no
  location. An unknown precision is rejected, not treated as exact.
- **Least data.** The server keeps the latest location and a bounded trail, not
  continuous tracking. No trackers, no third-party scripts.
- **One codebase.** Fewer copies of every rule means fewer places for a rule to
  drift apart.

## 2. One Rust codebase instead of four stacks (ADR-0007)

**Problem.** The project first shipped a Go backend, a Python backend, a
vanilla-JavaScript web client and a Kotlin Android client over one wire
contract. Every consent, tile and security rule had to be mirrored by hand, and
the map logic existed in three languages.

**Decision.** Rust became the only application language. One crate serves
desktop, Android and iOS through `cfg(target_os)`; the server shares its types
with the clients.

**Rejected.** Keeping the Go service and the Kotlin app. That kept more
mature tooling but multiplied the places where a consent rule could be wrong.

**Cost.** Android and iOS need Rust toolchains, and a small Java bridge remains
for platform APIs with no Rust binding (ADR-0017). The map renderer is the one
documented exception to "Rust only" (ADR-0020).

## 3. Modular services behind a gateway (ADR-0008)

**Problem.** Authentication, users, locations, maps and diagnostics have
different load and failure profiles, and a review asked for a stack that can be
split across machines.

**Decision.** One shared handler library builds several independently runnable
binaries (auth, users, locations, map, diagnostics, admin). A gateway routes by
path; `pinpoint-server` merges them for local development and the demo.

**Rejected.** A set of separately versioned microservices. The shared library
keeps one contract and one test suite.

**Cost.** More processes to operate, and shared state (sessions, rate-limit
counters) has to live in PostgreSQL rather than in memory. Release 3.0.1 moved
the auth counters into PostgreSQL for this reason.

## 4. Opaque server-side sessions, not JWTs (ADR-0012)

**Problem.** A JWT with a refresh token means two credentials to protect, a
refresh endpoint and a revocation story that still needs a server lookup.

**Decision.** One 256-bit random session token in an `HttpOnly`, `SameSite=Lax`
cookie (`Secure` off loopback), bound to a CSRF token that every unsafe request
echoes in `X-CSRF-Token`. Passwords use Argon2id.

**Rejected.** JWT plus rotating refresh tokens (ADR-0003), which added code
without adding a security property once the session row is checked anyway.

**Cost.** Every request reads session state, so replicas must share it. The idle
timeout defaults to 2 hours.

## 5. Consent as data (the core model)

**Problem.** Most location products treat an accepted friendship as permanent
access.

**Decision.** A share is a separate row: one owner, one friendship, a direction,
a precision (`exact`, `approximate`, `city_only`), an optional expiry and an
active flag. The friend-location read re-checks all of them on every call, and
precision is applied on read.

**Rejected.** A per-friend "can see me" switch, which has no expiry, no
precision and no direction.

**Cost.** More UI: the share sheet, the confirmation summary and the states
(active, paused, expired, revoked) all have to be explained to the user.

## 6. Encryption: what is protected and where (ADR-0010, ADR-0023, ADR-0025)

- **Private notes** (label, message, photo) are encrypted at rest with
  AES-256-GCM under `DATA_ENCRYPTION_KEY`. A database dump or backup alone does
  not reveal them. Coordinates are not encrypted, because the server queries and
  filters them; they rely on database roles and volume protection.
- **Chats** use an ECIES construction (X25519, HKDF-SHA256, AES-256-GCM,
  Ed25519 signatures). The server stores only envelopes and public keys. Signal's
  library was rejected because it is AGPL-3.0 and the repository is MIT, and a
  hand-written Double Ratchet was rejected as unsafe. The accepted limit is that
  there is no forward secrecy and one key bundle per account.
- **Two-factor codes** use HMAC-SHA1 (ADR-0027), because common authenticator
  apps implement only SHA-1 and a SHA-256 code would never match.

## 7. Maps without leaking queries (ADR-0011, ADR-0020, ADR-0026)

**Problem.** Public tile, search and routing servers see every query, and their
usage policies forbid production use.

**Decision.** Service endpoints are configurable, with self-hosted services as
the production default. The Moldova basemap is served from the operator's own
server, and the offline pack (PMTiles, SQLite search, Valhalla routing) works
without a network. Satellite and terrain layers stay off until the user turns
them on, and the privacy page names each provider. The OpenStreetMap
attribution is always visible.

**Cost.** Packs are large (the web Moldova pack is about 220 MB), and search and
routing in the demo still use public services unless the geo stack is running.

## 8. Demo choices

The demo script starts the server in memory with fictional accounts, so no real
data is involved and the state disappears when the server stops. The public
Render deployment was suspended, so the demo is local by design.

## 9. What was verified on 2 December 2026

| Check | Result |
|---|---|
| `cargo build --locked`, `cargo test --locked` | pass, 0 failures |
| `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings` | pass |
| `scripts/smoke.ps1` against a fresh in-memory server | 32 passed, 0 failed |
| Demo server `/health` | healthy, version 3.0.1 |
| Unauthenticated `/api/v1/auth/me`, `/admin/overview`, `/locations/friends` | 401 |
| Response headers on the demo server | CSP on HTML, `nosniff`, `X-Frame-Options: DENY`, HSTS, `Referrer-Policy: no-referrer` |
| Docker stack | not started: Docker was not running, so the gateway, PostgreSQL and replica behaviour were not exercised |

## 10. What is still open

- The Docker/PostgreSQL stack was not run end to end in this session; it needs
  `scripts/e2e.ps1` against the gateway before it is called verified.
- The fallback keychain master key is stored in the app-data folder; moving it
  to Android Keystore or DPAPI is only planned
  (`docs/security/keychain-master-key-plan.md`).
- The server reloads the whole database on each request; the fix is only planned
  (`docs/performance/db-reload-plan.md`), so the service suits small trusted
  groups and not a large user base.
- Notes are encrypted at rest, but locations are not.
- Transitive crates with advisories and no fixed upgrade are recorded as accepted risk in `audit.toml`; the list was not re-audited today.
- The pack catalog signature check exists but is not yet enforced.
- Email password recovery is not built.
