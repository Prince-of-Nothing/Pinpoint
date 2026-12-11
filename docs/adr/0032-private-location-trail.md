# 0032. A private location trail, kept 7 days, owner-only

Date: 2026-12-10

## Status

Accepted. Amends [ADR 0005](./store-latest-location-only.md) for the private trail only. ADR 0005 still governs what other people can see: the latest location, and nothing else.

## Context

ADR 0005 stores one latest location per user and says no history is kept, because no MVP feature needed it. It also says movement trails would need a new, separately governed store and their own ADR.

The app now shows the owner's own movement: the "Today" list and the map line. Those need a short run of past points, and the latest point alone cannot draw them. Friends must not see this history. The privacy page already tells people about it, but no ADR records the decision or its limits.

## Decision

We will keep a private trail for each account alongside the latest location.

- Each published location adds one point to the account's trail (`record_location`, with a row in `pinpoint_location_history` on Postgres).
- Only the owner can read the trail: `GET /api/v1/locations/history` returns the owner's points from the last 24 hours and nothing about anyone else. Friends see only the latest location, as ADR 0005 requires.
- A pruning task deletes points older than 7 days, once an hour, on every service that owns locations. The delete is global and idempotent across replicas.
- Account deletion removes the trail with the rest of the account's data (`sql_delete_user` lists `location-history`). The erasure test in `tests/account_deletion_postgres.rs` checks every table that names an account.
- The trail holds the same precision as the latest location. It is not snapped to the approximate grid used for approximate shares.

## Consequences

- Positive: the owner gets a usable recent trail. Retention is bounded in time, enforced in code (`prune_location_history`, unit-tested in `src/server/state/locations.rs`), and stated on the privacy page.
- Negative: a database breach can reveal up to seven days of one person's movement, where ADR 0005 reveals one point. This is the cost ADR 0005 avoided. The owner accepts it for the trail feature.
- Negative: the Postgres prune and erasure paths run only with `PINPOINT_TEST_PG_ADMIN_URL` set. No CI job sets it, so those paths are checked by hand.
- Any longer retention, any friend-visible history, or any trail stored outside this table needs a new ADR.
- The 7-day retention is longer than the 24-hour read window, so the extra days serve only as a buffer. Shortening retention is a one-line change to `prune_location_history`, and it is the owner's call.
