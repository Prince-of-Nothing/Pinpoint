# 0030. Live updates over server-sent events

Date: 2026-12-04

## Status

Accepted

## Context

Clients learned about new messages, friend requests, shares and friends' locations by asking again on a timer. The web client asked for messages every 5 s and for social data every 30 s. The native client refreshed everything every 30 s and polled the messages screen every 5 s.

Every client multiplied the requests, and a change could take up to one full interval to show. Each service already reloads its store from Postgres every 5 s, so the server already knows when something changed. It did not tell the clients.

## Decision

We will push a signal over server-sent events. Clients keep one stream open per area and fetch the data again when a signal arrives.

- Two endpoints: `GET /api/v1/messages/stream` on the messages service and `GET /api/v1/locations/stream` on the locations service. Each service runs in its own process, so each stream carries only the signals its own process can produce.
- A signal carries no content. It names the event (`messages`, `locations`) or says that signals may have been missed (`resync`). Clients then call the existing GET endpoints, so every access rule stays where it is.
- Signals reach a stream in two ways. A handler that changes data signals the affected people at once. A refresh from Postgres diffs the store before and after and signals whoever can see what changed, which covers changes made by other replicas and by other services.
- The server recalculates who may see what on each signal: sender and recipient for a message, the reader for a read receipt, and the friends who hold a visible share for a location, an SOS alert, a share change or a friendship change.
- A stream sends a comment line every 20 s. The request deadline skips the two stream paths. The gateway turns buffering off for them and allows 75 s of silence before it drops the upstream connection.
- The native client reads the stream with its own HTTP client, which has no total timeout. It reconnects with backoff from 1 s up to 30 s. Every connect triggers a full refresh, because signals are not replayed. The web client uses `EventSource`, and the same catch-up runs when it opens.
- The timers stay as a fallback. A client polls an area on its timer only while that area's stream is down.

Alternatives considered:

- **WebSockets.** Two-way messaging is not needed, and the gateway would need a different configuration. Rejected.
- **Postgres LISTEN/NOTIFY.** It would deliver across replicas at once and would replace the refresh diff. It needs a dedicated listener connection per replica and a new failure mode. Deferred; the diff already covers the same ground within one refresh tick.
- **Signals that carry the data.** This would move access checks into the stream and make it a second read path. Rejected.

## Consequences

- Changes made on the same replica reach open streams at once. Changes made on another replica reach them within one refresh tick, which is at most about 5 s.
- Signals are not replayed. A client that was disconnected fetches everything when it reconnects.
- Every open stream holds one connection on the gateway and one request on its service. Heartbeats keep idle streams open, and the 75 s gateway timeout detects dead ones.
- The change is one-directional. Sending a message still uses `POST`, and the stream does not carry messages.
- Not covered yet: the web map page still polls friends' pins, share expiry happens on the clock and sends no signal, and the public HTTPS gateway template has no messages route.
- The gateway still reaches services through per-request DNS resolution, so connections to the services are not pooled. Streams keep their own connections alive; ordinary requests are unchanged.
