# 0033. Showing a Planned Route to Chosen Friends

Date: 2026-12-15

## Status

Accepted.

## Context

The owner wants friends to follow a trip: the planned line, where it ends, when the traveller
expects to arrive and where they are now. Every kind of sharing must be chosen per friend and be
off until turned on. A route says more than a position: it says where someone is going.

## Decision

We will add a `share_route` switch to the existing per-friend share, off by default, and keep at
most one shared route per person on the server (`pinpoint_routes`).

A friend is shown a route only while the share is active, unexpired and **exact**, its switch is
on, and the route has not expired. Pausing, coarsening or letting a share lapse turns the switch
off, so it does not come back by itself. A route expires two hours after its arrival time, and never lasts more
than 24 hours. Showing a route is a separate, deliberate press for each trip. The client sends the
current position once with it, measured by the device (ADR-0032), never typed or picked.

Neither the switch nor a route is queued for later when the server cannot be reached.

Alternatives rejected: a **separate permission table** would repeat the friendship, expiry and
revocation rules that the share row already enforces. **Sharing every planned route
automatically** would reveal searches the person never meant to tell anyone. **Routes on coarse
shares** would give away the exact places the share is meant to hide.

## Consequences

Friends can follow a trip and it ends by itself. The server can read the route, as it can read
locations; it is not end-to-end encrypted. The position shown with a route is the last one
published: the desktop app does not send new ones on its own, so it goes out of date during a
trip unless the person shares it again. The web client does not show or create routes yet.
