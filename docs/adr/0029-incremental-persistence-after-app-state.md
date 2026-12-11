# 0029. Finish Moving Persistence Behind AppState Incrementally

Date: 2026-12-03

## Status

Proposed. Builds on ADR 0028, which is accepted and is not changed by this record.

## Context

ADR 0028 moved the HTTP layer off the database client and gave every storage
operation a name in `AppState`. Two pieces were deliberately left for later:

1. **32 hand-sequenced write-through calls remain.** Handlers in `auth_handlers.rs`
   (10), `email_handlers.rs` (10), `users_handlers.rs` (6), `locations_handlers.rs` (4),
   `admin_handlers.rs` (1) and `oauth_handlers.rs` (1) change the in-memory store and
   then call a `sql_*` method. Forgetting the call loses data on restart. The count is
   held by the ratchet in `tests/architecture.rs` (`HAND_SEQUENCED_WRITE_THROUGH`): it
   may fall, and it may not rise.
2. **A persistence trait was rejected for now.** ADR 0028 considered a `Persistence`
   trait with a Postgres and a null implementation. It would have about sixty methods
   behind boxed futures. The in-memory mode already plays the null implementation
   (`pg: None`), so the trait would be a rename with no second backend to justify it.

The remaining calls are the security-sensitive ones: MFA replay protection, the
email-change code limit and credential writes. Those are the ones that most need a
single operation that both changes the store and writes it.

A large change now would move consent, credential and MFA rules out of the handlers
in one step, with the Postgres paths unexercised in CI. That is the risk ADR 0028 named.

## Decision

We will keep the persistence trait deferred and finish the move one handler module at a
time, in this order:

1. **Credential and MFA writes** (`auth_handlers.rs`, `email_handlers.rs`). Each write
   becomes an `AppState` operation such as `record_mfa_step` or `change_email`, which
   changes the store and writes through in one call. The operation is tested against
   the in-memory store and, when `PINPOINT_TEST_PG_ADMIN_URL` is set, against Postgres.
2. **User and friendship writes** (`users_handlers.rs`).
3. **Location and admin writes** (`locations_handlers.rs`, `admin_handlers.rs`,
   `oauth_handlers.rs`).

For each module, the change lowers its allowance in `HAND_SEQUENCED_WRITE_THROUGH` in
the same commit. No module may move before its Postgres test exists.

The trait is reconsidered only when a second real backend exists, or when a module
needs two stores that must stay consistent.

Alternatives considered:

- *Build the persistence trait now.* Rejected: a large mechanical change with no
  second backend, and the Postgres paths are not run in CI.
- *Domain services that own lock and write* (`service.save_share(cmd)`). This is the
  right end state, and each module move is a step toward it. It is not done in one
  change because it moves consent and credential rules at the same time.

## Consequences

- Each step is small and reviewable, and the ratchet shows progress.
- Until the three modules move, a handler can still forget a write-through. The
  ratchet stops new ones from appearing; it does not remove the old ones.
- The Postgres tests become a prerequisite for each move. Running them needs a
  database and `PINPOINT_TEST_PG_ADMIN_URL`, so they are a release gate, not a
  pull-request check, until CI has a database job.
- Known open bug, found while reading ADR 0028: with Postgres, unfriending leaves the
  friendship's rows in `pinpoint_shares`. Reloads now drop any share whose friendship is
  gone (`Store::drop_orphaned_shares`), so the rows are never served. The rows still
  exist in the database. Removing them, and adding a foreign key from `pinpoint_shares`
  to `pinpoint_friendships`, is left to the friendship step above. A foreign key across
  two services needs a `REFERENCES` grant that one role cannot both give and use, so it
  must be designed with a Postgres test.
