# 0034. Save Check-ins and Emergency Alerts When They Are Made

Date: 2026-12-15

## Status

Accepted.

## Context

Check-ins and emergency alerts were the last records saved only by the whole-store write that
follows every change: each such write inserted or updated every one of them from that replica's
memory. Their ids came from a counter in memory. With Postgres this had four faults. Two replicas
writing at once gave out the same id, and one row overwrote the other: a test with twelve
simultaneous check-ins kept six. A replica holding an older copy could restore a deleted row or
undo a resolve. A refused write was only logged, so the person was told an alert was saved when it
was not. And every change to anything rewrote every row.

ADR 0029 moves the hand-sequenced write-through calls. These records made none, so it did not
cover them.

## Decision

We will write each check-in and alert in the `AppState` operation that creates, changes or
deletes it, take
their ids from database sequences (migration 27), report a refused write to the caller, and remove
them from the whole-store write. An alert is saved before the location it publishes.

Alternatives rejected: **locking around the whole-store write** would not stop stale replicas
restoring rows. **Rewriting the storage layer** would move consent and credential rules at once,
which ADR 0029 rejected.

## Consequences

The same rule now covers shares, friendships, locations, routes, check-ins and alerts: one row,
written by the operation that changes it. Migration 27 must run before the new server starts.
Stop old replicas first: one still counting ids in memory could use a number the sequence has not
reached. The `pinpoint_state` JSON snapshot is still written after every change; retiring it
(ADR 0010) is separate work. Shares and friendships still take their ids from each replica's own
counter, so two replicas writing at once can still overwrite one of those rows; they need the same
sequences, in a later migration.
