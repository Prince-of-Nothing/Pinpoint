# 0028. Handlers Reach Storage Through AppState Operations

Date: 2026-12-03

## Status

Accepted. Extends ADR 0008 (modular services) and ADR 0019 (self-service account
deletion), whose list of what an erased account loses is now defined once in code.

## Context

The server keeps its working data in an in-memory `Store` and writes through to
Postgres when `DATABASE_URL` is set. A design review of the server against the SOLID
principles found that the HTTP handlers knew too much about both halves:

- **Handlers held SQL.** `list_history`, `list_notes` and `delete_note` in
  `locations_handlers.rs` ran their own `sqlx` queries and branched on whether a
  pool existed, so the HTTP layer depended on the database client and on where the
  data lived.
- **Most handlers sequenced persistence by hand.** They locked the store, changed it,
  released the lock and then remembered to call the matching `state.sql_*` method.
  Forgetting the call loses data on restart, and nothing checks it.
- **"What an account owns" was written four times.** The admin console, the users
  service and the persist-time tombstone filter each had their own list of the
  collections to clear, and `sql_delete_user` had a fourth in SQL. They had drifted:
  the admin console left messages, message keys, private notes and the trail in
  memory; neither handler removed a friend's share *to* the erased account, or the
  account's reports and audit rows, although Postgres and the tombstone filter do.
  In memory-only mode that data stayed until restart. With Postgres the 5-second
  refresh hid it.

## Decision

1. **The database pool is private to `src/server/state/`.** `AppState::pg` is no longer
   `pub`, so a handler cannot run SQL. It asks `AppState` for an operation named for
   what it means: `erase_account`, `save_note`, `notes_of`, `delete_note`,
   `location_trail_since`, `revoke_share`, `delete_check_in`, `account_is_active`,
   `throttle_auth`, `uses_postgres`, `storage_mode` and `probe_database`. Each hides
   whether the data is in Postgres or in memory.
2. **An account's data is defined once.** `Store::erase_users` lists everything that
   belongs to an account, matching what `sql_delete_user` removes from Postgres.
   `AppState::erase_account` runs it, revokes the sessions and deletes the database
   rows, in that order, and the admin console, the users service and self-service
   deletion all call it. The persist-time filter `strip_deleted_users` calls
   `erase_users` too. Adding a per-user collection to `Store` is one edit.
3. **A test holds the line.** `tests/architecture.rs` fails if an HTTP-layer module
   mentions `sqlx` or the pool, and it caps the hand-sequenced `sql_*` calls per
   module so the number can fall but not rise.

Alternatives considered:

- *A `Persistence` trait with a Postgres and a null implementation.* Rejected for now.
  About sixty methods behind boxed futures would be a rename: the in-memory mode is
  already the null implementation (`pg: None`), and `AppState` is `Clone + Debug`.
  The trait earns its cost when a second backend exists.
- *Domain services that own both the lock and the write* (`service.save_share(cmd)`),
  so handlers only translate HTTP. This is the right end state. It is deferred because
  it moves consent, credential and MFA rules out of the handlers, and the Postgres
  paths cannot yet be exercised in CI.

## Consequences

- A handler cannot reach the database. Moving SQL is a change inside `state/`.
- Erasure is the same on every path. The admin console now removes the same data as
  self-service deletion, and a friend no longer sees a share to an account that is gone.
  `tests/router_probe.rs` runs all three delete routes against one assertion.
- 32 hand-sequenced `sql_*` calls remain, in the auth, email-change, users, admin,
  OAuth and location-upsert handlers. They are the security-sensitive ones: MFA replay
  protection, the email-change code limit, credential writes. Each becomes an
  `AppState` operation the next time its handler changes, and the cap in
  `tests/architecture.rs` is lowered as they go.
- The Postgres branches of the moved operations (`location_trail_since`, `notes_of`,
  `save_note`, `delete_note`) keep their SQL and bind order unchanged, but this change
  ran them only in memory. Run `PINPOINT_TEST_PG_ADMIN_URL` tests and a live-database
  smoke test before a release.
- Found while doing this and not changed: `pinpoint_shares` has no foreign key to
  `pinpoint_friendships`, and `sql_delete_friendship` does not delete the friendship's
  shares. With Postgres, unfriending leaves the share rows behind, and the next refresh
  loads them back as inert shares the owner still sees in their list. Fixing it means
  a `DELETE` on a table the users service may not own, so it needs a role-aware test
  first.
