# Goal: the map works for a signed-in user

Scope: the web client at `/` (`web/app/`), which runs on the shared MapLibre
foundation in `web/map/map.js`. The native desktop and Android maps are a
separate follow-up; they share the server routes but not this UI code.

## Outcome

A signed-in user opens the map and can:

1. see their own location dot and have the map follow it,
2. search for a place or an address and centre the map on the result,
3. get a route from their location to a chosen place and be guided along it,
4. see the friends who share their location with them on the map.

## Acceptance criteria

Each criterion is checked by `web/app/test/live-maps.cjs` (headless Chromium,
geolocation granted), `web/app/test/guidance.mjs` (pure logic) or a static check
in `web/app/test/navigation-ui.mjs`. The table names the check for each row.

| # | Criterion | Check |
|---|-----------|-------|
| A1 | After sign-in with location allowed, the "You" dot is visible and the map centres on it. No overlay covers it. | Live: the topmost element at the dot's centre is inside `.pin-self`. |
| A2 | The locate button starts follow mode (`aria-pressed="true"`). When the position changes, the dot moves without any click. Dragging the map stops camera follow but keeps the dot live. A second press stops following. | Live: change the mocked position and read the dot's new lat/lon. |
| A3 | On an insecure origin (plain HTTP, not localhost) the locate button says that location needs a secure connection, not a generic error. | Static: `web/app/test/navigation-ui.mjs`. |
| A4 | Location blocked for the site produces "Location is blocked for this site…", and the map stays usable. | Static: `web/app/test/navigation-ui.mjs`. |
| A5 | Typing three or more characters and pressing Enter lists places. Choosing one opens the place sheet and centres the map on it (within 0.001°). | Live. |
| A6 | If the server cannot be reached, search says so and still answers from saved places and the map on screen. | Static + existing `search-feedback.mjs`. |
| A7 | Directions start from "My location" when the position is known. A route line and the step list appear. If the origin and destination are within 25 m, the UI says "You're already here" and sends no route request. | Live + `guidance.mjs`. |
| A8 | Start shows the current step and the distance to the next manoeuvre. Passing a manoeuvre advances the step. More than 60 m off the route for two fixes recalculates from the current position. Within 30 m of the destination it says "You have arrived". | `guidance.mjs` (synthetic route and fixes). |
| A9 | A friend who shares with you appears as a labelled marker that is not covered, and in the "Sharing with you" strip. Revoking the share removes the marker. | Live with two accounts, plus existing `social-poll.mjs`. |
| A10 | The page sends no third-party requests except the opt-in online basemap. Friend pins, locations and account data never leave the origin. | Existing "no external requests" checks. |
| A11 | The empty-state prompt does not cover the map. It can be dismissed with "Not now". | Live: `elementFromPoint` at the map centre is the canvas. |
| A12 | No CSP violations on the map page. Map styles are inserted through CSSOM, not as an inline `<style>` text node. | Live: `securitypolicyviolation` listener stays empty. |
| A13 | The look stays premium: existing tokens only, light and dark both work, phone width has no horizontal scroll. | Visual check at 1280 px and 390 px. |
| A14 | The default basemap is the Moldova copy kept on the user's own server (`PINPOINT_PACK_DIR`), read from disk, not from the release host. Without a local copy the online map or the offline install is offered instead. | Live: `PINPOINT_EXPECT_PACK=1` in `web/app/test/live-maps.cjs`, plus the server test `cargo test --lib local_pack`. |
| A15 | The native map page (desktop map window and Android WebView) shows real friends, searches, shows the own dot and follows it, and guides a started route from the device position. | `web/map/test/native-page.cjs` against `node web/map/serve.mjs 8090`, with the app's routes mocked. |
| A16 | The native map follows the user: Locate toggles following and a fresh fix comes every five seconds. | Unit: `follow_due` in `src/ui/map.rs`. |

## Providers

| Need | Provider | Why | Self-host setting |
|------|----------|-----|-------------------|
| Place search and reverse | Nominatim (OSM data) | Free, open, already integrated | `PINPOINT_NOMINATIM_URL` |
| Car routing (driving) | OSRM | Free, open, already integrated | `PINPOINT_OSRM_URL` |
| Walk and bike routing | OSRM foot and bike profiles | Public demo serves car only | `PINPOINT_OSRM_FOOT_URL`, `PINPOINT_OSRM_BIKE_URL` |
| Basemap, opt-in | OpenFreeMap (free, no key) | Already the online option | `pinpoint-online-style` meta |
| Basemap, offline | Moldova PMTiles pack, installed by the user | No third party at view time | none |

The public demo endpoints in `src/osm.rs` are demo defaults only, as
[`docs/OSM_POLICY.md`](../OSM_POLICY.md) says. Production must self-host
Nominatim and OSRM.

## Diagnosis (headless Chromium against `pinpoint-server`, Windows)

- **Location dot (A1).** The dot and the locate call work. The dot is hidden
  because `.map-empty-state` is a full-map overlay at 0.9 to 0.99 opacity. It
  covers the basemap and everything on it, including the dot and friend pins.
- **Permissions.** Chromium grants geolocation on `127.0.0.1`. Plain HTTP on
  another host has no `navigator.geolocation`, and the app shows a generic
  "not available" message (A3).
- **Follow (A2).** Only one fix is taken. Nothing follows the device.
- **Search (A5).** Works while the server reaches Nominatim. It fails with
  the message "Can't reach the Pinpoint server" when it does not (the default
  is the public demo).
- **Directions (A7).** The origin defaults to the map centre. After a place is
  chosen the map centre is that place, so the route is 0 m long.
- **Guidance (A8).** The banner keeps the first step. It does not advance,
  does not detect off-route and does not announce arrival.
- **Friends (A9).** The server returns the friend's location correctly. The
  marker sits under the overlay from the first criterion.
- **Strict CSP (F-15).** `style-src 'self'` blocks the popup stylesheet that
  `web/map/map.js` injects as a `<style>` text node. The web app's CSP does
  not block its own geocoding or routing calls: they are same-origin
  `/map/search` and `/map/route`.
- **Map token (F-7).** The loopback token guards only POST and DELETE on the
  native map server. It is not part of the web app's GET routes, so it does
  not block navigation here.

## Out of scope

- Native desktop and Android map UI (egui and the Java bridge).
- A default basemap change. Tiles stay opt-in because they reveal the viewed
  area to OpenFreeMap. The owner decides whether to change this.
- Voice guidance.

## Done means

`web/app/test/live-maps.cjs`, `web/app/test/guidance.mjs` and the existing web
checks pass, and `cargo fmt`, `cargo clippy -D warnings`, `cargo build --locked`
and `cargo test --locked` pass on the branch.
