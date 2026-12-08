# Privacy Policy & Consent Model

*(Design document for an academic project. The public policy is served at `/privacy`; this file is the longer design and consent note.)*

## What we collect
| Data                        | Why                                   | Retention                  |
|-----------------------------|---------------------------------------|----------------------------|
| Email + Argon2id hash        | Account identification/authentication | Until account deletion     |
| Display name (pseudonymous) | Shown to consenting recipients        | Until changed/deleted      |
| Role/flags (admin, locked…) | Access control                        | Until changed/deleted      |
| **Current location publish**| Only to serve explicitly granted shares | Overwritten by next publish; deleted with the account |
| **Private trail (owner-only)** | Your Today list and map line | 7 days retained, last 24 hours returned; deleted with the account |
| Share permissions           | The consent records themselves        | Until revoked/expired      |
| Friendship relations        | Precondition for any share            | Until removed              |
| Emergency alert (SOS)       | Tells friends with an active share you need help; location and time, sent only when confirmed | Until resolved, or account deletion |
| Check-ins                   | A place and time you record yourself; never in the background | Until deleted, or account deletion |
| Private notes               | Your own notes, encrypted on the server (ADR-0025) | Until deleted, or account deletion |
| Two-step sign-in            | Authenticator secret and hashed recovery code | Until turned off, or account deletion |
| Google / GitHub sign-in     | Provider account ID, email and name, only where the server is configured (ADR-0024) | Until account deletion |
| Saved places, GPS tracks, nicknames | On the device only; never sent to the server or friends | Until deleted in the app or app data cleared |

## What we do NOT do
- No advertising, no profiling, no third-party analytics, no data sales. Ever.
- No background tracking: the server stores only what you actively publish.
- No implicit access: **friendship does not grant visibility** — only explicit, directional
  `SharePermission` records do, each with precision, an optional label, and an optional expiry.
- No covert features: everything a recipient can see, the sharer can see and revoke instantly.
- No OSM query leakage: only user-initiated searches/routes/POIs reach the OSM
  services, and production self-hosts them (ADR-0011); friend coordinates never
  leave Pinpoint.
- No hidden phone-home: the only automatic external request is at most one
  GitHub releases feed check a day for the same app version, plus one after
  installing a new version (ADR-0015, ADR-0018). It can be turned off in
  Profile & settings. It sends only `Pinpoint/<version>` as the User-Agent — no
  account, location, friend or device data. GitHub sees the request IP, as with
  any HTTPS request. Manual checks from About always remain available.
- **No IP-based or covert geolocation.** We never derive location from IP
  addresses, WebRTC candidates, call metadata or similar side channels. We do not
  store IP addresses for tracking or analytics. If a short-lived security hash is
  ever needed for rate limiting, it is a **keyed HMAC** (not a plain hash) with a
  short retention; it is pseudonymous, used only for abuse prevention, and never
  for location or profiling.

## Optional online map layers
The web map opens offline. Three layers are off by default and, while on, load
map images straight from their provider (ADR-0021, ADR-0026):

| Layer | Provider (host) |
|---|---|
| Streets (online map) | OpenFreeMap — `tiles.openfreemap.org` |
| Satellite | EOX Sentinel-2 cloudless 2016, CC BY 4.0 — `tiles.maps.eox.at` |
| Terrain (hill shading, 3D relief) | Terrain Tiles on AWS Open Data — `elevation-tiles-prod.s3.amazonaws.com` |

Each provider sees the requester's IP address and the tile coordinates of the
area on screen. None of them receives account data, friend pins, shares, notes
or published locations. The CSP admits exactly these hosts for images and
fetches, and nothing else. 3D buildings use the vector tiles already loaded.

## Diagnostics you choose to send
- The web client keeps the latest uncaught error in memory only. Nothing is sent
  until you press **Send report**.
- A crash report contains the error name, message and a short stack, with URLs
  and query strings removed and token/password-like fields redacted. It never
  contains location, IP address, account email, session cookie, CSRF token or a
  device identifier.
- The manual **Help & diagnostics** form sends only the category and the message
  you type.
- Reports are used for debugging and abuse handling, not analytics or profiling.

## The consent lifecycle
1. **Grant** — sharer creates a permission naming one recipient, one precision level,
   an optional label, and optional expiry.
2. **Use** — each recipient read re-validates the permission server-side (state, pause, expiry).
3. **Pause / Resume** — temporary freeze without destroying the grant's audit trail.
4. **Revoke** — immediate, complete; next request already fails. No grace period, no cache.
5. **Expire** — automatic equivalent of revoke at the timestamp the sharer chose.

## Transparency controls for users
- View every active grant you've given (who, precision, label, expiry).
- See who has *asked* nothing — recipients gain access only when you grant it.
- Freshness honesty: stale/dead indicators prevent others from over-trusting old data.
- Account deletion removes identity, relations, permissions, and current location.

## Data subject rights (implemented intent)
- **Access**: profile, friendships, permissions and current publish are visible in the app. A machine-readable export is not available yet.
- **Rectification**: profile update endpoints.
- **Erasure**: delete account cascades to relations/permissions/locations.
- **Objection/withdrawal**: revoke = withdrawal, effective immediately.

## Developer & deployment hygiene
- Demo/seed identities are fictional; never test with real user data.
- Logs must not include location coordinates or password material.
- **Implementation status (1.5.0):** the hosted build stores the latest
  location server-side so it can enforce shares and precision. Locations are not
  encrypted end to end, and no per-user location key exists on the device. The
  public policy at `/privacy` states this. Do not describe the current build as
  E2E for server-delivered locations.
- Any future feature that would extend collection (trails, regions, messaging) requires
  a written threat/privacy analysis in `docs/` **before** implementation (see ROADMAP gates).

## Competitive context (why this model)

See the [wiki competitive analysis](https://github.com/Prince-of-Nothing/Pinpoint/wiki/Components-07-Competitive-Analysis) for the full analysis. The
short version:- **Life360-style harvesting** collects precise geolocation, driving events,
  motion activity and advertising identifiers, and discloses location/movement
  data to business partners for monetisation (with opt-outs). Pinpoint collects
  none of that: no trackers, no ads, no partner sharing, no profiling.
- **Apple's Advanced Data Protection** is the reference model for a future
  E2E location design: keys would live on the device (OS keychain) and the
  server would store ciphertext only. Pinpoint does not do this yet.
- **Organic Maps / OsmAnd** are the reference for privacy-first offline maps:
  no account, no trackers, OSM data, open source.
- **Pinpoint's differentiator** is directional, per-recipient consent
  (direction + precision + expiry) on top of E2E encryption — no mainstream
  location-sharing app combines both.
