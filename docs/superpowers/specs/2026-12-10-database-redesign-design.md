# Pinpoint database redesign

**Status:** Proposed. Nothing here is applied, and no migration is written until the owner approves this document. Owner decisions (b) to (h) are open (section 9).
**Date:** 2026-12-10
**Scope:** The Postgres schema, roles, grants and column types. Not the in-memory store, the API or the clients.
**Related:** `docs/adr/0010-normalized-encrypted-database.md`, `db/schema/00-target.sql`, and the reconnaissance behind this note (`data/db-recon-2026-12-10.md`, gitignored).

## 1. Intent and why

The live schema is 19 tables, all in `public`, all named `pinpoint_*`. Several sensitive columns are readable by roles that have no need for them:

- TOTP seeds are stored in plaintext (`users.rs:734`, written from `auth_handlers/mfa.rs:91`).
- CSRF tokens are stored in plaintext (`sessions.rs:220`).
- Email and full name are readable by the diag, locations and messages roles (`02-grants.sql:44, 54, 74`).
- The diag role reads every location table and the session rows (`02-grants.sql:38-40, 45`).
- The admin service runs as the users role, which has ALL on `pinpoint_users` (`02-grants.sql:20`, `docker-compose.yml:368`).
- The auth and users roles have ALL on `pinpoint_state`, the whole-store snapshot (`02-grants.sql:9, 20`).
- The email-change digest is an unkeyed SHA-256 over a six-digit code (`email_handlers.rs:37-41`). A database reader can try every code in seconds.
- Timestamps mix `TEXT` and `TIMESTAMPTZ`. Nine `user_id` columns have no foreign key, and `sessions` has none either.

The aim is that a read of the database, or a compromise of any one service, reveals as little as possible.

## 2. Goals, non-goals and anti-goals

**Goals**
- Least privilege per service role, enforced by grants rather than by convention.
- Credentials and session material only in a private `auth` schema, stored as digests or ciphertext.
- Small typed rows: `timestamptz`, `boolean`, `bytea` digests, lookup tables for enum-like text.
- Every step additive and reversible until a final drop that the owner approves.

**Non-goals**
- Encrypting location coordinates. That is a separate design, because it breaks spatial queries.
- Changing password hashing. Argon2id is adequate. Legacy PBKDF2 hashes stay verifiable and are rehashed on the next login (`security/password.rs:39-50`).
- Opaque table names. A dump shows the structure anyway, so separation and grants do the protecting.

**Anti-goals**
- No single-step drop or rename of live data.
- No broadening of grants, even temporarily, to make a migration easier.

## 3. Approaches

**A. New schemas, then expand, migrate and contract, one domain at a time (recommended).** Create empty `auth`, `app` and `ops` schemas. Each domain gets new tables, a backfill, a cut-over behind a flag, a row-count check, and then revocation of the old grants. The old tables stay until the owner approves a drop. Every step can be rolled back, and each domain can be tested alone.

**B. In-place renames with compatibility views.** Less work, but the old names stay in the catalogue, the base-table grants still have to be right, and views hide type and constraint problems. Rejected.

**C. A fresh database and a one-off copy.** The simplest end state, but it needs a maintenance window for the whole system and has no partial rollback. Rejected for a system with live users.

A is the only option where each step can be rolled back and tested alone, and the code change per domain is small enough to review. It also fits the migration runner, which records versions and skips what already exists (`migrations.rs:436-522`).

## 4. Target layout

**Schema `auth`:** `accounts` (id, email, role, is_active, must_change_password, auth_method, created_at); `credentials` (Argon2id or legacy hash string, TOTP ciphertext with a key id, MFA last step, failed-login count, locked-until); `recovery_codes` (SHA-256 digest, used_at); `sessions` (digest of the session id, user id, CSRF digest, auth method, mfa_pending, created_at, last_seen_at); `email_changes` (user id, new email, keyed code digest, attempts, expires_at).

**Schema `app`:** `profiles` (user id, display name, username); `friendships`; `shares`; `locations`; `checkins`; `emergencies`; `location_history`; `place_notes`; `messages`; `message_keys`; `domain_versions` with its triggers, re-created on the new tables in M2.

**Schema `ops`:** `diagnostic_reports`; `admin_audit`; `rate_limits`.

`pinpoint_schema_migrations` stays in `public`, because the runner queries that name (`migrations.rs:452, 506, 534, 538`).

**Placement check against the code.** Where the draft placement is wrong, the right one is in the last column.

| Object | Draft | What the code shows | Decision |
|---|---|---|---|
| `schema_migrations` | not placed | Services read it at boot (`02-grants.sql:79`). | Stays in `public`. Service roles get USAGE on `public`, never CREATE. |
| `counters` | ops | Next-id counters for users, friendships, shares, check-ins, emergencies, reports and audit (`state/mod.rs:984-1010`). ADR-0010 retires them. | Do not move. Keep until M5 so ids stay stable, then retire. |
| `rate_limits` | auth | All five service roles hold the grant (`02-grants.sql:17`), and the throttle runs in the shared middleware (`mod.rs:135-141`). | `ops`, with per-role grants. Digests only. |
| `friendships` | app, written by users | The users service writes friendships (`02-grants.sql:20`). | The users role writes `app.friendships` as well as `app.profiles`. |
| account erasure | per-role grants | Fifteen deletes across the domains (`users.rs:910-926`). A users role with DELETE on each would be a wide grant. | One SECURITY DEFINER function, `app.erase_account(bigint)`, owned by the migrator. The users role gets EXECUTE only. |
| session validation | auth only | Every authenticated request reads the session row, including `csrf_token`, and checks the account is active (`sessions.rs:296-310`, `users.rs:688-705`). | Functions `auth.session_lookup(digest)` and `auth.account_status(id)`, with EXECUTE granted to the service roles. A service sees the CSRF digest, never the raw token. |
| `profiles` (id and name only) | app | The loader reads more for non-owners: email, role, is_active, flags, auth method, public key (`users.rs:215`). | Blocked by the loader, not the grants. See section 5. |
| `sessions.expires_at` | a column | No expiry column exists. Expiry is computed from `last_activity` and `created_at` against two settings (`sessions.rs:93-148`). | Keep computed expiry. Add a column only if the owner asks. |
| `email` | plaintext | Sign-in looks up email in memory (`auth_handlers/mod.rs:258, 411`). | Readable in `auth.accounts` only, plus a keyed lookup digest. Encryption is owner decision (f) in section 9. |

Last-seen is written at most every five minutes per session (`sessions.rs:455-459`), so `last_seen_at` is not a per-request write.

## 5. Roles and grants

| Role | Schema | Privileges |
|---|---|---|
| `pinpoint_migrator` | owns `auth`, `app`, `ops` | DDL only. No runtime data access. |
| `pinpoint_auth` | `auth` | Read and write `accounts`, `credentials`, `recovery_codes`, `sessions`, `email_changes`. Read `app.profiles` (id, name). |
| `pinpoint_users` | `app` | Read and write `profiles` and `friendships`. EXECUTE on `app.erase_account`. No credential access. |
| `pinpoint_locations` | `app` | Read and write `shares`, `locations`, `checkins`, `emergencies`, `location_history`, `place_notes`. Read profiles through a view. EXECUTE on the session and account functions. |
| `pinpoint_messages` | `app` | Read and write `messages`, `message_keys`. Read profiles through a view. EXECUTE on the session and account functions. |
| `pinpoint_diag` | `ops` | INSERT on `diagnostic_reports`. No access to location tables or session rows. EXECUTE on the session functions for its authenticated routes. |
| `pinpoint_admin` (new) | `auth`, `ops`, `app` | Read profiles. Read and update `diagnostic_reports`. Insert and read `admin_audit`. EXECUTE on the auth functions for role, active, reset and revoke. No direct credential reads. |

Every role: `REVOKE ALL ON SCHEMA public FROM PUBLIC`. No grant to `PUBLIC`.

Three rows of this table are wrong for the code as it stands, and the code forces the change:

- **The loader.** At boot and after each version bump, each service loads users (with email), friendships, locations, diagnostics and, for messages, the message domain into memory (`mod.rs:757-800`, `domains.rs:16-27`). The grants that diag, locations and messages hold on those tables are what the loader uses. Revoking them first breaks reads. The loaders also treat a failed query as empty (`friendships.rs:34-36`, `diagnostics.rs:38-40, 62-64`), so the break would show as missing data, not an error. M4 changes each service to load only what it needs, and each Postgres test asserts that its loads are non-empty.
- **Password step-up.** Self-deletion checks the password against the hash the users service loaded (`users_handlers.rs:510-520`). My call: move that check into the auth service, so the users role never reads credentials.
- **Session access for diag.** The draft gave diag no session access. Diag serves authenticated routes, and every such request runs the session check (`mod.rs:148`), so diag needs the session functions, not the table. Its access is EXECUTE only, which keeps the CSRF digest and the table out of its reach.

Risk to record: `app.erase_account` takes any user id. Authorisation stays in the application, as it does now. A compromised users service could erase any account, as it can today.

## 6. Column types and keys

- All timestamps `timestamptz`. The code writes RFC 3339 text in two shapes, `to_rfc3339()` with `+00:00` and `diagnostics.rs:17` with `Z`, and compares them as text (`locations.rs:332, 349, 366, 451`). The backfill parses both and fails loudly on any row it cannot parse.
- Session ids and CSRF values as 32-byte `bytea` digests (SHA-256). Today the table stores `hash_session_id(raw)`: the SHA-256 of the 64 ASCII characters of the cookie value, written as 64 hex characters. The raw cookie is never stored (`sessions.rs:32-35`, insert at `sessions.rs:210`). Lookup hashes the presented cookie the same way (`sessions.rs:297`). The digest in `auth.sessions` is the same value, decoded to 32 bytes. CSRF values are the exception: they are stored raw (`sessions.rs:220`) and compared raw in constant time (`mod.rs:170-173`), so the new lookup compares the SHA-256 of the presented header with the stored digest.
- Booleans as `boolean`.
- Enum-like text as `smallint` with a lookup table and a foreign key. Values are in section 7.
- Every `user_id` is a foreign key to `auth.accounts(id)`, with ON DELETE CASCADE. The one exception is the audit link, which decision (c) settles.
- Ciphertext as `bytea`, with the key id, nonce and ciphertext in separate columns. The current note format is `enc:v1:` plus base64 of nonce and ciphertext (`state/mod.rs:511-513`), so the backfill splits each value into the new columns under the current key id.
- Account ids are copied, not reissued, so clients keep their ids.
- All SQL names are unqualified today, for example `FROM pinpoint_users`. Each query moves to a qualified name in the same commit as its table, and a test fails if a migrated module still uses an unqualified name.
- Coordinates stay `double precision` (non-goal).

## 7. Enum-like values in the code

The runtime enforces none of these. The ADR-0010 target CHECK constraints came from an older design and differ from the code, so they are not reused as written.

| Column | Values in code | Where |
|---|---|---|
| `users.role` | `resident`, `admin` | `users.rs` inserts; `bin/admin.rs:99` |
| `users.auth_method` | `email`, `anonymous`, `oauth`, `deleted` | `auth_handlers/mod.rs`, `anonymous.rs`, `oauth_handlers.rs:91`, `users.rs:948` |
| `sessions.auth_method` | `email`, `anonymous`, `oauth` | `create_session` callers, for example `auth_handlers/mod.rs:365` |
| `friendships.status` | `pending`, `accepted`, `rejected` | `users_handlers.rs` (e.g. 627, 744) |
| `shares.direction` | `to_friend`, `from_friend`, `mutual` | `locations` writers |
| `shares.precision_level`, `locations.precision_level` | `exact`, `approximate`, `city_only` | `locations` writers |
| `checkins.kind` | `manual`, `scheduled`, `trip` | `locations_handlers.rs:873` |
| `diagnostic_reports.category` | `crash`, `map`, `routing`, `connectivity`, `other` | `diagnostic_handlers.rs:25` |
| `diagnostic_reports.status` | `open`, `triaged`, `closed` | `diagnostic_handlers.rs:26` |
| `domain_versions.domain` | `users`, `friendships`, `locations`, `diagnostics`, `messages` | `domains.rs:16-27`, `migrations.rs:342` |
| `admin_audit.action` | `user.role_change`, `user.active_change`, `user.must_change_password`, `user.password_reset`, `user.delete`, `user.self_delete`, `user.recover`, `user.create`, `user.email_change`, `user.email_change_request`, `user.mfa_enable`, `user.mfa_disable`, `user.session_revoke`, `user.sessions_revoke_all`, `user.password_change`, `diagnostic.triage` | `record_admin_action` call sites (admin and auth handlers) |

Free text with limits: `diagnostic_reports.platform`, at most 40 characters and validated (`diagnostic_handlers.rs:105-116`). The audit `target` is `user:<id>` for user actions (`admin_handlers.rs:219-226`). Other target shapes are not verified.

Mismatches with the target: `passkey` is in the target but not the code. `deleted` is in the code but not the target. `check_ins.status` and `emergencies.resolved_at` exist only in the target.

## 8. Ordered migration steps

Each step is one migration appended to `MIGRATIONS` in `src/server/migrations.rs`. The last current version is 25, so the first new one is 26. Each step has a rollback and a Postgres test. Postgres tests do not run in CI today, so section 10 also changes CI.

- **M1: schemas and roles.** Create `auth`, `app`, `ops`. Revoke PUBLIC's usage on those three schemas, and grant USAGE per the matrix in section 5. The migrator does not own `public`, so a GRANT or REVOKE on it is a silent no-op. The public revoke and the public usage grants are therefore in `db/02-grants.sql`, which the superuser runs. M1 needs CREATE on the database for the migrator, or the three schemas created first. No data moves. Rollback: `db/rollback/m1-down.sql`. Test: `db/tests/m1-schemas-test.sql`, each role sees its own schema and no other.
- **M2: new empty tables.** Create the tables, constraints, lookup tables and functions from section 4 and section 6, with no grants on live data. Rollback: drop them, they are empty. Test: constraints reject the wrong values in section 7 and accept the right ones.
- **M3: backfill.** SQL where it can do the work. Session ids are hex-decoded only, with no second hash: the stored value is already the digest of the cookie, and hashing it again would break every lookup. No raw cookie has been stored, because the table and the hashing were added in the same commit (`ebe49c24`). A row that is not 64 hex characters is skipped and logged. CSRF values are hashed with SHA-256 over the stored raw value, by the same convention as session ids. TOTP seeds are encrypted with the AEAD key and its key id. Pending email changes are expired at backfill, not re-keyed, so users request the code again. These are Rust jobs run by the migrator, with the keys from the environment. Rollback: truncate the new tables; old tables are untouched. Test: row counts match per table; a sample of TOTP seeds decrypts to the original; a session from the old table authenticates through the new lookup.
- **M4: cut over one domain at a time,** sessions first, each behind a flag, with a row-count check at the switch. The loader change from section 5 lands in the same step as its domain. Old tables stay written during the window. Rollback: switch the flag back. Test: two replicas, one writing and one reading, see the same data.
- **M5: revoke old grants.** Revoke the runtime grants on the old tables and assert that no service role can read them. Rollback: re-grant. Test: every service role gets permission denied on each old table.
- **M6: drop.** Drop the old tables and `pinpoint_state` in a later release, only after owner approval. Rollback: restore from the encrypted backup. Test: `pending_migrations` still passes on a fresh database.

**Live rollout (the owner runs these steps, not the agent).**

1. Before: confirm the database name. Confirm that `pinpoint_migrator`, `pinpoint_auth`, `pinpoint_users`, `pinpoint_locations`, `pinpoint_messages` and `pinpoint_diag` exist. Confirm that the highest version in `pinpoint_schema_migrations` is 25.
2. As superuser: create the NOLOGIN role `pinpoint_admin` if it is missing, then run `GRANT CREATE ON DATABASE <db> TO pinpoint_migrator`.
3. Run the migrator with the migrator's connection string. It records version 26. Confirm that the highest version is 26, and that `auth`, `app` and `ops` exist and are owned by `pinpoint_migrator`.
4. As superuser: run `db/02-grants.sql`. It grants public usage to the six roles first, then revokes PUBLIC's usage, then sets the table grants. Each service keeps access throughout.
5. Restart the services. Each one must boot without a pending-migrations panic.

The order matters. A service panics at boot while any version is pending (`state/mod.rs:712`), so restart the services only after steps 3 and 4 have run.

Rollback, only while the new schemas are empty: run `db/rollback/m1-down.sql` as the migrator. It drops the three schemas and removes the version-26 record. Then, as superuser, run the previous `db/02-grants.sql` from git history, and run `GRANT USAGE ON SCHEMA public TO PUBLIC`. The old file does not restore PUBLIC's usage on its own.

## 9. Owner decisions

Open. The design proposes an answer for each but does not act on any of them.

- **(b) Drop `pinpoint_state`.** Recommendation: revoke its grants in M1 and drop in M6.
- **(c) Admin audit links for erased accounts.** Recommendation: on erasure, replace the user id with a tombstone id. The trail stays and the link to the person goes.
- **(d) Old table names.** Recommendation: cut over to the new names, with no views, because views keep the old names alive in the catalogue.
- **(e) Where the keys live.** Recommendation: the server environment, as `DATA_ENCRYPTION_KEY` does now. Each ciphertext carries a key id, and a rotation procedure is written down. The AEAD key and the HMAC pepper never come from the database.
- **(f) Location encryption.** Separate design. Also open: whether email is encrypted, or kept readable in `auth` only with a keyed lookup digest (section 4).
- **(g) Maintenance window or dual-write.** Recommendation: dual-write per domain in M4, so no window is needed.
- **(h) Postgres for the test gate on this machine.** Docker Desktop is stopped here. Starting it is the owner's action.

## 10. My calls

These are my choices, for the owner to override.

- Add a Postgres service to `ci.yml`, so the DB tests run in CI instead of passing by skipping.
- Cut over each domain in its own commit, flagged `[SECURITY]` or `[INFRA]` as it applies.
- A separate `pinpoint_admin` role, not the users role.
- Erasure moves into the single `app.erase_account` function.
- The HMAC pepper and AEAD key become new environment settings, documented in `.env.example` and `docker-compose.yml`.
- The password step-up moves to the auth service.

**Not verified.** Read from code and SQL only. No Postgres is available on this machine, so no migration and no Postgres test has been run. The claims that the `pinpoint_state` snapshot is empty under compose and that no service writes it are inferred from code. The admin audit action list comes from the call sites that pass a literal; a call that passes a variable could add an action. The audit target shapes other than `user:<id>` are not checked. I did not check whether the current note encryption binds associated data. If the new layout requires it, the note values must be decrypted and re-encrypted, not split, and M3 is longer.
