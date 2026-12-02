# Pinpoint — store listing draft

## Short description

<!-- short:start -->
Share your location with chosen friends, at the precision you choose.
<!-- short:end -->

Character count: 69, including spaces (limit: under 80).

## Long description

<!-- long:start -->
Pinpoint is a location-sharing app built around one rule: being friends with someone does not let them see where you are. You choose who can see you, how precise the location is, and when sharing stops.

What you can do
• Share your location with individual friends, at exact, approximate, or city-only precision. Set an expiry, pause a share, or revoke it at any moment.
• See the friends whose location you can see, and whether a location is fresh or out of date.
• Check who can see you in one place.
• Check in at a place, and keep private notes and a private trail that only you can see.
• Add friends by their username, not by uploading your contacts. Names and email addresses are revealed only to friends you accept.
• Send one-to-one messages to accepted friends. Messages are end-to-end encrypted, and you can compare safety numbers to confirm.
• Search for places and get directions using OpenStreetMap data.
• Lock the app with a PIN, or use biometric unlock on Android.

What Pinpoint does not do
No ads, no analytics, no trackers, no profiling, and no data sales. No location from your IP address. No always-on tracking: the server stores only the location you publish.

Good to know
Pinpoint is an academic project, not a production-hardened service. Shared locations are stored on the server so it can enforce your sharing rules; they are not end-to-end encrypted. Pinpoint is open source and can be self-hosted.
<!-- long:end -->

Character count: 1,444, including spaces and line breaks (limit: under 2,000).

## Keyword ideas

1. private location sharing
2. friend locator
3. consent-based sharing
4. OpenStreetMap
5. no-ads location app

## DRAFT — owner must verify before publishing

Plain-language privacy summary. This is a draft, not the published policy. It must match `docs/PRIVACY.md` and the published `/privacy` page before it goes on a store listing.

### What Pinpoint collects

- **Account data:** email address and a password hash (Argon2id), display name, and account status (for example, administrator or locked). Your name and email are shown to friends you accept.
- **The location you publish:** your latest point, plus a private trail. The app shows you the last 24 hours; the server is designed to keep 7 days and removes older points on your next publish, not on a schedule.
- **Sharing records:** who you shared with, at what precision, for what purpose, and when it expires; also your friendships.
- **Private place notes**, if you add them. Only you can see them in the app; the text is encrypted, but attached photos are not encrypted at rest (see known gaps).
- **Diagnostics you choose to send:** category, message, app version and platform, plus your numeric id and public handle if you are signed in. No email, IP address, coordinates, or device identifier is included.
- **Not collected:** advertising ID, contacts, analytics, profiling data. Pinpoint does not store IP addresses for tracking.

### Where your data goes

- **The Pinpoint server you use** (the project can be self-hosted). Shared locations are stored there so the server can enforce who sees what, at what precision, until when. They are **not end-to-end encrypted**, and there is no per-user location key on the device.
- **Messages are separate:** one-to-one messages between accepted friends are end-to-end encrypted, and the server stores ciphertext only.
- **OpenStreetMap services** (Nominatim search, OSRM routing, Overpass points of interest): search sends your query; routing sends the two route endpoints. If you choose "navigate to friend", that friend's coordinates become the route destination sent to the routing service.
- **Optional map layers** (Streets, Satellite, Terrain), off by default: OpenFreeMap, EOX, or AWS see your IP address and the tile area on screen. No account data, pins, notes, or shares are sent.
- **GitHub release check**, at most once a day and opt-out: sends only the app version as the User-Agent; GitHub sees your IP as with any HTTPS request.

### What stays on your device

- Session, bookmarks, preferences, and the optional app lock PIN (stored as an Argon2id hash).
- Crash reports and rolling logs stay on the device until you choose to send them.
- Android biometric unlock uses the platform biometric prompt.

### Known gaps and things to verify

- **Locations are not end-to-end encrypted.** Do not describe them as E2E in the listing or policy.
- **Note photos are not encrypted at rest.** A photo attached to a private note is stored as-is; a database operator or backup can read it.
- **Trail retention is approximate.** Old points are pruned when you next publish, not by a scheduled job; a user who stops publishing may keep rows older than 7 days.
- **Diagnostics are pseudonymous, not anonymous** when you are signed in (numeric id and public handle attached).
- **Keychain fallback:** where no platform keychain is available, the fallback stores its master key in the app data folder next to the encrypted entries.
- **Session revocation** is immediate on a single server; a second server replica can keep a cached session until its idle timeout.
- **Policy text needs a fix:** `docs/PRIVACY.md` says friend coordinates never leave Pinpoint, but the security fact-check found that "navigate to friend" sends them to the routing service. Correct the policy before publishing.
- **Verify on the build you ship:** HTTPS with HSTS, a `Secure` session cookie, edge rate limits, and the store's background-location declaration. Browser and app-store review requirements are outside this draft.

## Sources

- Clone: `C:\Users\Dinusauuuur\AppData\Local\Temp\opencode\pinpoint-store-clone` (branch `Beta`, no checkout; README read via `git show HEAD:README.md`).
- `docs/PRIVACY.md`
- `docs/midterm2/reviews/live-security-a11y.md`
- `docs/midterm2/reviews/report-security-factcheck.md`
- `docs/midterm2/reviews/artifact.md`
- `docs/midterm2/reviews/native-today.md`
- `docs/security/threat-model-publish-readiness.md`
