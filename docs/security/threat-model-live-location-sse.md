# Threat model: live location and live updates (SSE)

Scope: how friends' locations, shares, emergency alerts and chat updates reach a
signed-in client over `GET /api/v1/locations/stream` and `GET /api/v1/messages/stream`,
and the REST calls that follow each signal. Out of scope: map tiles, offline packs, the
admin console and the account lifecycle (see `threat-model-publish-readiness.md`).

## Data flow and trust boundaries

1. Client (browser, desktop, Android) to Caddy (public TLS, profile `public`).
2. Caddy to the gateway (nginx). The gateway trusts `X-Forwarded-For` from Caddy's
   fixed address only, and Caddy replaces any header the visitor sent.
3. Gateway to the app. Session cookie checked on every request; writes also need the
   CSRF token.
4. The app publishes signals. A signal carries only the event name and `"changed"`,
   never a payload. Clients then fetch the data from the authorised REST endpoints.

The recipient set is computed when a change is published (`location_viewers`): an
accepted friendship with a visible share. A stream carries no other data.

## Assets

- Live position of each user, and the trail behind it.
- Which friends are sharing, and at what precision.
- Emergency (SOS) alerts.
- The session that grants all of the above.

## Consent rules the code enforces

- A friend sees a location only with an accepted friendship and an active,
  unexpired share in `to_friend` or `mutual` direction (`visible_share`).
- Precision is applied before the data leaves the server: exact, about 1 km
  (approximate), or about 10 km (city only).
- An SOS alert follows the same consent as the location it belongs to.
- Trails and notes are readable by their owner only.

## Threats and status

| # | Threat | Status | Where it is handled |
|---|---|---|---|
| T1 | Stolen session reads friends' locations over REST | Mitigated: revocation on logout, logout-all, password change, deactivation. MFA is optional | `session_auth`; `delete_user_sessions` |
| T2 | A revoked session keeps its open stream and keeps receiving signals | **Fixed** (`fad52341`): each stream re-checks its session every 30 s and ends when it is gone | `live_stream_checked`, `stored_session_is_live`; test `a_revoked_session_ends_its_stream` |
| T3 | One account opens streams without limit and exhausts the server | **Fixed** (this change): at most 8 open streams per user per signal kind; the ninth gets 429 | `try_subscribe`, `MAX_STREAMS_PER_KIND`; test `a_user_cannot_hold_unlimited_streams_of_one_kind` |
| T4 | Login rate limit bypassed by choosing `X-Forwarded-For` | **Fixed** (`42992d9e`): the gateway trusts only Caddy's address, and Caddy overwrites the header | `docker/nginx-gateway.conf`, `docker/Caddyfile`, `tests/gateway_trust.rs` |
| T5 | A stream reveals another user's data | Mitigated by design: signals carry no payload and go only to the computed recipients. Tested: a stranger's stream gets no location events | `EventHub::publish`; `a_subscriber_hears_only_its_own_user_and_area` |
| T6 | Cross-site page reads the stream | Mitigated: the stream sends no CORS headers, so a cross-origin page cannot read it. The stream is a GET and changes nothing | response headers |
| T7 | A friend publishes a location for someone else | Mitigated: publishing uses the caller's own id only | `publish_location` |
| T8 | A viewer keeps seeing a location after the share ends | Mitigated: the recipient set is recomputed on every publish, so a revoked viewer gets no further signals. A client may still show the last fetched point until it refreshes | `location_viewers` |
| T9 | Timing of a friend's updates is visible to viewers | Accepted: viewers can already see the location, and signals only say that something changed | design |
| T10 | Forged or unverified client-supplied accuracy | Accepted, low: the value is stored as sent and only affects the display | `publish_location` |

## Residual risks

- A stream has no maximum lifetime. It stays open while the session is live and the
  client is connected. Add a maximum lifetime if long idle connections become a problem.
- The stream cap is per replica. Across N replicas a user can hold up to 8 × N streams.
- The stream cap does not stop many accounts from opening streams. Registration is
  limited per client address (10 per hour), and the gateway now reads that address
  correctly, but a proxy-level connection limit would add a second layer.
- SOS and location signals are delivered to viewers only. A viewer with a stale
  client can show an old position until it reconnects or refreshes.

## Checks run

- Cross-account matrix on the local stack: stranger and friend requests against shares,
  locations, notes, check-ins, alerts, chats, profiles, friendships and sessions were all
  refused where they should be (33 cases, no leaks).
- Streams: a stranger received no location events while the viewer did, and payloads
  carried no data fields.
- Revocation and the stream cap are covered by the unit tests named above.

## Recommendations, in order

1. Confirm in production that Caddy overwrites `X-Forwarded-For` (`header_up`), and
   that the gateway's trusted address matches Caddy's.
2. Add a maximum stream lifetime (for example one hour) and a per-replica stream limit.
3. Add a proxy-level connection limit in front of `/api/v1/*/stream`.
