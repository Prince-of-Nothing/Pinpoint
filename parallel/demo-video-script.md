# Pinpoint — 90-second backup demo (shot list)

Use this if the live demo or network fails. Record at 1920×1080 / 30 fps against the local demo server (`scripts/demo.ps1`), signing in as Alice and Bob, with Alice's 2-point trail and Bob's single point pre-seeded (`docs/midterm2/Demo-Script.md` §1.6). Keep the cursor still except where a shot says otherwise; `assets/` below means `docs/midterm2/assets/`.

Shots 5–6 have no still in `assets/`; capture them live. Shots 4 and 9 are native-client frames — add a small "native client" lower-third if the rest is web.

| # | Time | Screen | Action on screen | Say (exact words) |
|---|------|--------|------------------|-------------------|
| 1 | 0:00–0:04 | Opening title over `assets/map-clean.png` | Fade in the Pinpoint wordmark and "Privacy-first location sharing for trusted friends"; slow push-in on the map. | "Pinpoint: location sharing where friendship is not consent." |
| 2 | 0:04–0:11 | `assets/01-login.png` | Sign in as Alice; hold on the form, then cut to the map. | "Sign in. Friendship still reveals nothing." |
| 3 | 0:11–0:20 | `assets/02-map.png` | Map opens on Chișinău; pan once; point at the search field and the Friends panel. | "The map is OpenStreetMap. Online tiles are opt-in; the offline pack is the alternative." |
| 4 | 0:20–0:30 | Route panel — `assets/08-route.png` (native frame) | Crossfade from the search field to the route panel; hold on the summary and turn list; point at the Car/Walk/Bike modes. | "Search a place, then get a driving route with turn-by-turn steps." |
| 5 | 0:30–0:44 | Sharing screen — live capture (no still; `assets/06-native.png` is the empty-state frame) | Bob's account: Friends → Alice's row menu → Sharing settings; set Exact location, 1 hour; check the summary; Save sharing; accept the browser confirm. Cut to the active row in "Who can see me". | "Bob shares exact location for one hour. The server checks owner, friendship, expiry and precision on every read." |
| 6 | 0:44–0:56 | Alice's map + Friend locations — live capture (no still) | Cut to Alice: Bob's exact pin on the map and his row under Friend locations. Pause in Bob's window; cut to Alice after reload → row gone. Resume → row back. Revoke → gone. | "Alice sees the exact point. Pause: gone. Resume: back. Revoke: gone for good." |
| 7 | 0:56–1:05 | `assets/03-today.png` | Open Today; point at "2 POINTS" and the newest-first rows; press Show trail; hold on the drawn trail. | "Today is Alice's private trail: two points, newest first, kept 24 hours." |
| 8 | 1:05–1:13 | `assets/04-note-card.png` | Hold on the saved "Cafe" note: label, message, photo; point at Show on map and Delete. | "Private notes attach a label, a message and a photo to a place. Owner only." |
| 9 | 1:13–1:21 | Offline map — `assets/07-offline.png` (native frame) | Cut to the offline map with a small "Network: offline" lower-third; hold on "Moldova · vector tiles ready"; pan once. | "Network off: the installed Moldova pack still draws the map." |
| 10 | 1:21–1:26 | `assets/05-mobile.png` | Phone-width frame; show the map and the bottom nav. | "The same app at phone width." |
| 11 | 1:26–1:30 | Closing card over `assets/map-clean.png` | Fade in "Friendship is not consent." and "github.com/Prince-of-Nothing/Pinpoint"; hold. | "Friendship is not consent. Pinpoint." |

Narration word count: 118 — under the 150-word limit.

Sources: `screenshots/` → `docs/midterm2/assets/` (01–08 plus `map-clean.png`), `sprint-plans/` → `docs/goals/maps.md` + `docs/midterm2/Checklist.md`; shot order follows `docs/midterm2/Demo-Script.md` §2.
