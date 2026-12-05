# Midterm 2 review archive

Merged on 2026-12-03 from nine review logs written during the Midterm 2 work. The original files are no longer tracked; their text is below in the order listed. Headings sit one level deeper than in the originals.

---

## artifact (originally reviews/artifact.md)

## Artifact review - v2.6.1 release and APK

**Checked:** 2026-11-18 10:48 +02:00, branch `docs/midterm2` (HEAD `5285bc6b`).
**Scope:** GitHub release `v2.6.1`, release asset, local APK, and the artifact
claims in `Midterm2-Report.md` and `Presentation.md`.
**Verdict:** all cited numbers / names / fingerprints are **correct**. Two
wording-precision corrections are suggested; no value needs changing.

### Tools

- `gh` CLI against `Prince-of-Nothing/Pinpoint`.
- Android SDK build-tools **36.0.0** at
  `<android-sdk>\build-tools\36.0.0`
  (`aapt`, `apksigner`).
- APK under test:
  `%TEMP%\opencode\pinpoint-android-2.6.1.apk`
  (pre-existing, not re-downloaded here).

### Release identity

`gh api repos/Prince-of-Nothing/Pinpoint/releases/latest`:

```json
{"draft":false,"html_url":"https://github.com/Prince-of-Nothing/Pinpoint/releases/tag/v2.6.1",
 "name":"Pinpoint 2.6.1","prerelease":false,"published_at":"2026-11-18T08:28:49Z",
 "tag_name":"v2.6.1","target_commitish":"main"}
```

- It is the **latest** release (also marked `Latest` by `gh release list`).
- Annotated tag `v2.6.1` = `3e48e1d7f295ffe21185b80eb0940a2ef39cad8d`, deref
  commit `345aa37f27424c46883a579e7badd257e075227f`; local and `origin` tags agree.
- Assets (2): `pinpoint-android-2.6.1.apk` (13,632,525 B,
  `application/vnd.android.package-archive`, digest
  `sha256:402b5c7614eab92babc735a3efa465161686363ece2c06df2deaa033ddaabc2e`)
  and `pinpoint-android-2.6.1.apk.idsig` (117,194 B). No other APK assets.

### APK file identity

```text
Length : 13632525
SHA256 : 402b5c7614eab92babc735a3efa465161686363ece2c06df2deaa033ddaabc2e
```

The local file is **byte-identical** to the published asset (size + SHA-256
match the GitHub asset digest). Local mtime 2026-11-18 10:28:22 +02:00 is
consistent with publication at 08:28:49Z.

### Manifest (`aapt dump badging`)

```text
package: name='com.pinpoint.desktop' versionCode='20601' versionName='2.6.1'
sdkVersion:'26'
targetSdkVersion:'35'
application-label:'Pinpoint'
launchable-activity: name='com.pinpoint.desktop.PinpointActivity'
native-code: 'arm64-v8a' 'armeabi-v7a'
```

`versionCode` is reproducible from the build: `Cargo.toml` version `2.6.1`
gives `2*10000 + 6*100 + 1 = 20601` via
`android/app/build.gradle.kts:14-17`.

Native libraries inside the APK (ZIP listing, complete `lib/` tree):

```text
lib/arm64-v8a/libpinpoint_desktop.so     21442296 B
lib/armeabi-v7a/libpinpoint_desktop.so   15641040 B
```

Two ABIs, exactly as claimed; no x86/x86_64 libraries. The release workflow
ships this universal build with `-Pabi=universal`
(`.github/workflows/release.yml:127-132`).

### Signature (`apksigner verify --verbose --print-certs`)

```text
Verifies
Verified using v1 scheme (JAR signing): false
Verified using v2 scheme (APK Signature Scheme v2): true
Verified using v3 scheme (APK Signature Scheme v3): true
Verified using v3.1 scheme (APK Signature Scheme v3.1): false
Verified using v4 scheme (APK Signature Scheme v4): false
Number of signers: 1
Signer #1 certificate DN: CN=Pinpoint, O=Pinpoint, C=MD
Signer #1 certificate SHA-256 digest: 2b326ca140f5d34ac61672fb3a5ec2596ced91f9a2fd618d50b52fe89dea7e49
Signer #1 certificate SHA-1 digest: d4ed97061962a791e116fb10ba1e1f20ee4984db
Signer #1 certificate MD5 digest: d7ba0ca7c0992ec82691b9e343116333
Signer #1 key algorithm: RSA
Signer #1 key size (bits): 4096
Signer #1 public key SHA-256 digest: 621a338de49a7e5d280da49c6c07af6050180438936d3a12b2146b24708bcda4
```

`verify` exits `0`. The certificate is not the throwaway build key
(`CN=Pinpoint Build`); the release workflow re-signs every tagged APK with the
secret release keystore and rejects a tag signed with the throwaway key
(`.github/workflows/release.yml:138-156, 164-166`). The documented release
keystore uses `CN=Pinpoint, O=Pinpoint, C=MD` and RSA 4096
(`android/README.md:204-210`), matching the certificate above.

v1 JAR signing is absent; this is fine because `minSdkVersion` is 26 and v2 is
supported there. The `.idsig` asset is only the v4 sidecar; v4 is not embedded
in the APK - the docs make no claim about it.

### Claim comparison

| Claim | Source | Observed | Result |
|---|---|---|---|
| v2.6.1 is the release / latest | `Midterm2-Report.md:9,30` | latest, not draft/prerelease | OK |
| `pinpoint-android-2.6.1.apk` | `Midterm2-Report.md:261` | exact name | OK |
| Size 13,632,525 B | `Midterm2-Report.md:261` | 13,632,525 B | OK |
| versionName `2.6.1` | `Midterm2-Report.md:262` | `2.6.1` | OK |
| versionCode `20601` | `Midterm2-Report.md:262` | `20601` | OK |
| `arm64-v8a` + `armeabi-v7a` | `Midterm2-Report.md:85,262`; `Presentation.md:132-133` | exactly those two | OK |
| Release-key certificate SHA-256 `2b326ca1...e7e49` | `Midterm2-Report.md:263-264` | exact match | OK |
| APK signed and verified | `Presentation.md:144,153` | v2 + v3 verify, exit 0 | OK |
| 13.6 MB signed APK | `slides.html:269` | 13.63 MB decimal (13.0 MiB) | OK |
| versionCode `20601` | `slides.html:268` | `20601` | OK |

The same certificate fingerprint also appears in `docs/midterm2/Handout.md:106`
and matches. (Handout is outside the requested comparison, noted for consistency.)

### Corrections (wording only, no wrong values)

1. `Midterm2-Report.md:263` (and `Handout.md:106`) say the APK is "signed with
   the Pinpoint release key (SHA-256 `2b326ca1...`)". The quoted digest is the
   **signing certificate** SHA-256; the RSA public key SHA-256 is
   `621a338de49a7e5d280da49c6c07af6050180438936d3a12b2146b24708bcda4`.
   Suggest: "signed with the Pinpoint release certificate (SHA-256 ...)".
   Someone comparing a key fingerprint would otherwise get a mismatch.
2. `Presentation.md:132-133` say "The 2.6.1 APK is signed for arm64 and
   armeabi-v7a." The signature covers the whole APK; the ABIs come from the
   packaged native libraries. Suggest: "The 2.6.1 APK ships native libraries
   for arm64-v8a and armeabi-v7a and is v2/v3-signed."

No change is needed to the size, versionName, versionCode, ABI list or
fingerprint values; they match the published artifact exactly.

### Not verified here (out of scope)

- Live `/health` version `2.6.1` / PostgreSQL
  (`Midterm2-Report.md:265,378`); no live endpoint was queried.
- The 14/14 live API, 9/9 UI, 7/7 offline and CI claims
  (`Midterm2-Report.md:244-267`; `Presentation.md:141-153`).
- Install/launch on a physical or emulated device.
- Whether the private release keystore is still solely held by the owner
  (not provable from public data; the certificate matches the documented
  release identity).
---

## deck-qa (originally reviews/deck-qa.md)

﻿# Deck QA - Midterm 2 slides

Scope: `docs/midterm2/slides.html` and `docs/midterm2/Pinpoint-Midterm2.pdf`
Branch: `docs/midterm2` (report only; nothing committed)
Method: headless Chromium via Puppeteer, viewport 1600x900, DSF 1, all 13
sections forced active in turn; print pass via `page.pdf({preferCSSPageSize:true,
printBackground:true})`; PDF checked page-by-page with PyMuPDF at 100 dpi and
full-size referenced PNGs reviewed directly.

### Verdict summary

- 13/13 slides render; no element leaves the 1600x900 slide box; no clipped text.
- 6/6 `<img>` references resolve (`naturalWidth > 0`), 0 failed requests.
- No email address appears in slide text. No test email/account is visible in any
  referenced screenshot.
- Contrast: lowest is 5.71:1 (red note on slide 3); all body/caption/accent text is
  7.63-15.47:1. WCAG AA normal-text pass.
- PDF: 13 pages, A4 landscape, every page has text and ink; no blank, broken or
  missing-image page.
- Open fixes: 1 global (on-screen slide numbers are covered by the nav buttons) and
  4 slide-level (slide 3 copy, slide 7 legibility, slide 8 cropped source image,
  slide 11 letterboxing).

### Per-slide results

`G1` = the global slide-number/navigation collision described below. It affects
the on-screen number on every slide but is not repeated as a separate failure in
each row.

| # | Slide | Text / overflow | Images (aspect, legibility) | Contrast | Number | Verdict |
|---|-------|-----------------|-----------------------------|----------|--------|---------|
| 1 | Title (`Pinpoint`) | Fits; hero title/sub/meta clear; no overflow | n/a | 8.41-15.47:1 | FIX G1 | PASS |
| 2 | The problem | 3 cards fit at ~473px each; all copy wraps cleanly | n/a | 7.63-15.47:1 | FIX G1 | PASS |
| 3 | The rule | Arrow + 3 cards fit; no clipping | n/a | red note 5.71:1; rest 7.63+ | FIX G1 | FIX (copy/visual mismatch) |
| 4 | Delivered | 6 cards in 3x2 fit; no clipping | n/a | 7.63-15.47:1 | FIX G1 | PASS |
| 5 | Architecture | Fits at 1600; print reflows the Web card to two lines but still fits | n/a | 7.63-15.47:1 | FIX G1 | PASS |
| 6 | Security + privacy | 2x5 checklist fits; caption fits | n/a | 7.63-15.47:1 | FIX G1 | PASS |
| 7 | Offline | Captions fit; no clipping | 1440x1000 shown at 696x484 (0.48x); UI labels render ~5-7px on screen and ~5px in the PDF. Aspect preserved but evidence text is not legible | 8.41-15.47:1 | FIX G1 | FIX (legibility) |
| 8 | Today + private notes | Captions fit; no CSS clipping | Left 694x564 shown 664x540 (0.96x), sharp. Right 626x842 shown 402x540 (0.64x), aspect correct, but the source PNG itself is cut at the top and left: "Cafe" touches the edge and the first body character is clipped | 8.41-15.47:1 | FIX G1 | FIX (cropped asset) |
| 9 | Native clients | Captions fit; no clipping | 1500x1000 shown 835x557 (0.56x); chrome labels readable, secondary body text small but non-essential; metrics at right are clear | 7.63-15.47:1 | FIX G1 | PASS (minor legibility note) |
| 10 | Verification | 4 metrics + 6-row table fit; no clipping | n/a | 7.63-15.47:1 | FIX G1 | PASS |
| 11 | Live demo | Ordered list fits; URL text fits | Image box 731x558, source 1055x900 (1.172). `object-fit: contain` leaves ~38px empty bars on both sides inside the border; image itself is not distorted | 8.41-15.47:1 | FIX G1 | FIX (letterbox) |
| 12 | Limitations + next | Two 6-item columns fit; no clipping | n/a | 8.41-15.47:1 | FIX G1 | PASS |
| 13 | Thank you | Close copy and URL fit; 2-line subtitle at 1600 (1 line in PDF) | n/a | 8.41-15.47:1 | FIX G1 | PASS |

### Global findings

#### G1. Nav covers every slide number (FIX)

Measured at 1600x900:

- `.num`: x 1469-1504, y 863-878.
- `.nav`: x 1430-1581, y 844-884.
- The next button (x 1476-1516) covers the number from 1476 onward, so only the
  first 7px of "1 / 13" is visible; the "/ 13" is always hidden. Nav z-index 5 wins.

Smallest fix: move the nav above the footer line.

`docs/midterm2/slides.html:112`

```css
.nav {
  position: fixed;
  right: 1.2rem;
  top: 1rem;
  bottom: auto;
  display: flex;
  gap: 0.4rem;
  z-index: 5;
}
```

Verified alternative if the nav must stay bottom-right: `bottom: 3.4rem` instead of
`1rem` clears the number at 900px height, but it sits only 4px below the enlarged
slide-11 image. Top-right is cleaner.

#### G2. Print CSS (PASS)

`docs/midterm2/slides.html:115-121` already:

- sets `@page { size: A4 landscape; margin: 0; }`;
- forces `.slide { display:flex; height:100vh; page-break-after:always; }`;
- hides `.nav`;
- preserves dark backgrounds via `print-color-adjust: exact`.

Generated PDF: 13 pages, no extra blank from the final `page-break-after: always`.
Slide 5 is the tightest reflow (Web card wraps to two lines) and still ends well
inside the 793px print height. No print fix required.

Optional hardening only, not needed with the current Chrome:

```css
@media print {
  .slide:last-child { break-after: auto; }
}
```

#### G3. Title slide (PASS, optional semantics)

Visually correct: date 18 November 2026, version 2.6.1, stack and platforms
present; the radial hero and 8vw brand fit at 1600x900 and in the PDF. Only
accessibility nit: the title is `<div class="brand">Pinpoint</div>`, so the deck
has no `h1`. Optional one-tag change with no visual effect:

```html
<!-- docs/midterm2/slides.html:128 -->
<h1 class="brand">Pinpoint</h1>
```

`.hero .brand` already overrides `h1` font sizing, so no CSS change is needed.
The title slide has no presenter name/affiliation; add it only if the rubric
requires identity.

#### G4. Images and privacy (PASS)

- All six referenced assets exist and load: `07-offline.png`, `08-route.png`,
  `03-today-card.png`, `04-note-card.png`, `06-native.png`, `map-clean.png`.
- No request failures, no 404, no external script or font requests.
- Slide text contains no `user@host` pattern.
- Referenced screenshots show no email and no named test account. Slide 9 shows
  "No friends yet"; slide 8 shows generic coordinates and a timestamp only.
- Not referenced, but do not reuse without redaction: `assets/05-mobile.png`
  displays the anonymous handle `@lively-forest-5583`.

### Exact slide fixes

#### F1. Slide 3: copy says "crossed arrow", but the arrow is a normal arrow

`docs/midterm2/slides.html:160`

```html
<p class="noarrow">Friendship alone shows nothing. No arrow is the default.</p>
```

This is the smallest correct fix. If the crossed arrow is desired instead, draw it
as a second arrow with a danger-colour slash and keep the original copy; that needs
new CSS and is not necessary for the message.

#### F2. Slide 7: screenshot evidence is too small to read

`docs/midterm2/slides.html:235-236`

Two 1440px desktop captures in 696px columns cannot carry readable UI text. The
cheapest content fix is to surface the key evidence as real text under the right
image:

```html
<div class="caption">
  Native map server routes on the installed graph; web routing is online (OSRM).
  <b>134.4 km · 1 h 38 min · Auto.</b>
</div>
```

This adds one wrapped caption line at 1600 and in print; content still ends above
the footer. If the full route panel must be readable, replace the right-hand
full-map shot with a 1:1 crop of the left routing panel (`assets/08-route.png`,
x 0-390, y 270-1000) at roughly 300-360px wide. No CSS change is needed for the
caption option.

#### F3. Slide 8: `04-note-card.png` is clipped in the source image

`docs/midterm2/slides.html:251` points at a PNG that is already cut: the "Cafe"
heading and the first body character touch the left/top edge, the card's top
rounded border is missing, and the orange accent line is cut at the right. CSS
cannot restore missing pixels.

Fix the asset, not the layout: re-export `assets/04-note-card.png` from the app at
2x DPR with the complete note card plus 16-24px of surrounding panel background on
all four sides. Keep the filename so the HTML stays unchanged. `.card-shot`
(`max-height: 60vh`) will still fit the new export. The left `03-today-card.png`
is correctly framed and sharp (0.96x) and needs no change.

#### F4. Slide 11: map is letterboxed inside its border

Measured: image box 731x558 but source aspect 1.172 means the picture content is
654x558, leaving 38px of panel background on each side inside the border. The
image is not distorted, but the empty bars are visible on screen and in the PDF.

`docs/midterm2/slides.html:315`

```html
<img class="shot fit-width" src="https://github.com/Prince-of-Nothing/Pinpoint/releases/download/v3.0.0/map-clean.png"
     alt="Pinpoint map with search and OSM attribution" />
```

Add after `docs/midterm2/slides.html:94`:

```css
.shot.fit-width { width: 100%; height: auto; max-height: none; }
```

Verified at 1600x900: element becomes 731x624, top 178, bottom 802; all map edges
and the search bar are preserved and the bars disappear. It still fits the slide
and reflows safely in print. Do not use `object-fit: cover` here: it crops the
search bar and the bottom attribution line.

### PDF checks

| Page | Content | Text chars | Ink | Images | Result |
|------|---------|-----------:|-----|--------|--------|
| 1 | Title | 225 | 1.36% | 0 | PASS |
| 2 | Problem | 375 | 2.35% | 0 | PASS |
| 3 | Rule | 418 | 2.76% | 0 | PASS |
| 4 | Delivered | 573 | 3.17% | 0 | PASS |
| 5 | Architecture | 593 | 3.65% | 0 | PASS |
| 6 | Security | 611 | 1.91% | 0 | PASS |
| 7 | Offline | 224 | 7.13% | 2 | PASS (small text) |
| 8 | Today + notes | 233 | 13.44% | 2 | PASS (clipped source) |
| 9 | Native | 338 | 12.16% | 1 | PASS |
| 10 | Verification | 558 | 3.80% | 0 | PASS |
| 11 | Live demo | 463 | 25.83% | 1 | PASS (letterbox) |
| 12 | Limitations | 558 | 2.00% | 0 | PASS |
| 13 | Thank you | 204 | 2.52% | 0 | PASS |

- Page count 13, media box 841.9x595.9pt (A4 landscape). `/Count 13`, 13 page objects.
- No page is blank: minimum 204 text characters and 1.36% non-background ink.
- All four image pages embed and render their images; no broken-image placeholder.
- The PDF carries the same slide 8 crop and slide 11 letterbox as the HTML, so
  regenerating after F3/F4 fixes both.
- Print-only reflow checked: slide 5 "ES modules · MapLibre · PMTiles" wraps to two
  lines and the PostgreSQL card still sits above the footer; no clipping.

### Commands used

- Puppeteer: `file:///<repo>/docs/midterm2/slides.html`
  at 1600x900, one screenshot per active slide.
- Print: `page.pdf({printBackground:true, preferCSSPageSize:true})` -> 13 pages.
- PDF inspection: PyMuPDF page count, page size, text length, image count and ink
  sampling at 100 dpi.

No files were changed except this report; nothing was committed.


---

## live-security-a11y (originally reviews/live-security-a11y.md)

## Live security and accessibility audit (Midterm 2)

**Target:** https://pinpoint-uj4y.onrender.com
**Server version:** `2.6.1` (from `/health`)
**Branch audited from:** `docs/midterm2`
**Date:** 18 November 2026, 08:47-08:54 UTC
**Tools:** `curl` (Windows 11), Puppeteer + Chrome 156.0.8078.47 (headless), Lighthouse 12.8.2
**Scope:** live deployment only. No source changes were made; this file is the only write. No commit.

### Verdict summary

| # | Check | Result |
|---|-------|--------|
| 1 | `GET /health` returns healthy + PostgreSQL | **PASS** |
| 2 | Security headers on `/` | **PASS** |
| 3 | Security headers on `/api/v1` | **FAIL** (no route, no headers; sampled API JSON responses also carry none) |
| 4 | CSP present and effective | **PASS** (with two permitted relaxations, see below) |
| 5 | `Strict-Transport-Security` | **FAIL** (absent) |
| 6 | Cookie `HttpOnly` | **PASS** |
| 7 | Cookie `SameSite=Lax` | **PASS** |
| 8 | Cookie `Secure` | **FAIL** (absent on HTTPS deployment) |
| 9 | Unauthenticated check-ins return 401 | **PASS** |
| 10 | Unauthenticated emergencies return 401 | **PASS** |
| 11 | Admin API unauthenticated returns 401 | **PASS** |
| 12 | Admin API as resident returns 403 | **PASS** |
| 13 | Lighthouse accessibility, login page (mobile) | **PASS - 100/100** |
| 14 | Lighthouse best practices, login page (mobile) | **PASS - 96/100** |
| 15 | Lighthouse accessibility / best practices (desktop) | **PASS - 100 / 96** |
| 16 | HTTP to HTTPS redirect | **PASS** (301) |
| 17 | Throwaway account deleted and session invalidated | **PASS** |

The failures above are deployment hardening gaps, not functional breakage:
security headers are attached per response in `src/server/web_handlers.rs`
(`secure()`), the session cookie builder in `src/server/auth_handlers.rs` has no
`Secure` flag in any environment, and no layer adds HSTS.

### 1. Health endpoint - PASS

```http
HTTP/1.1 200 OK
Content-Type: application/json
```

```json
{"database":"connected","mode":"postgres","status":"healthy","version":"2.6.1"}
```

Matches the report's v2.6.1 / PostgreSQL claim.

### 2. Security headers

#### 2.1 `/` - PASS

```http
HTTP/1.1 200 OK
Content-Type: text/html; charset=utf-8
Cache-Control: no-store
content-security-policy: default-src 'self'; img-src 'self' data: https://tiles.openfreemap.org; script-src 'self' 'wasm-unsafe-eval'; worker-src 'self'; style-src 'self' 'unsafe-inline'; font-src 'self'; connect-src 'self' https://tiles.openfreemap.org; base-uri 'none'; frame-ancestors 'none'; form-action 'self'; object-src 'none'; manifest-src 'self'
cross-origin-embedder-policy: require-corp
cross-origin-opener-policy: same-origin
cross-origin-resource-policy: same-origin
permissions-policy: geolocation=(self), camera=(), microphone=(), payment=(), usb=()
referrer-policy: no-referrer
x-content-type-options: nosniff
x-frame-options: DENY
```

`/privacy` returns the same set with `Cache-Control: no-store`. This is a strong
baseline: clickjacking blocked twice (`frame-ancestors 'none'` + `X-Frame-Options:
DENY`), MIME sniffing off, no referrer leakage, no third-party script origins,
and geolocation restricted to self.

#### 2.2 `/api/v1` - FAIL

```
GET /api/v1        -> 404, Content-Length: 0, no security headers
GET /api/v1/        -> 404, no security headers
GET /api/v1/sync-status        -> 200 application/json, no security headers
GET /api/v1/locations/check-ins -> 401 application/json, no security headers
```

Example 401 response headers in full (Cloudflare ephemerals omitted):

```http
HTTP/1.1 401 Unauthorized
Content-Type: application/json
cf-cache-status: DYNAMIC
Server: cloudflare
x-render-origin-server: Render
```

No CSP, `X-Content-Type-Options`, `X-Frame-Options`, `Referrer-Policy` or
`Permissions-Policy` leaves on any sampled API response, error or success. The
headers are not middleware; `secure()` is called by the HTML/asset handlers
only. The `/api/v1` prefix itself is not a route, so its 404 is expected, but
the absence on real JSON endpoints is the actual finding.

#### 2.3 CSP assessment - PASS

The policy is present and same-origin by default, which is what the report
claims. Two relaxations are real and should be stated rather than hidden:

- `style-src 'self' 'unsafe-inline'` - needed by MapLibre inline styles.
- `script-src 'self' 'wasm-unsafe-eval'` - needed for the SQLite WASM build.

There is no `report-uri`/`report-to`, so violations are not collected. That is a
monitoring gap, not a bypass.

#### 2.4 HSTS - FAIL

`strict-transport-security` is absent on `/`, `/privacy` and all API responses.
Lighthouse's `has-hsts` audit reports an item of severity `High`: "No HSTS
header found" (the audit is `informative`, so it does not lower the score).
The site does redirect `http://` to `https://` with `301`, so a first visit is
upgraded, but there is no protection after that against a downgrade on a later
request.

### 3. Session cookie flags

A throwaway account was registered with a unique address
(`midterm2-audit-20261118@example.com`). Registration response:

```http
HTTP/1.1 201 Created
Content-Type: application/json
Set-Cookie: session_id=<64 hex chars>; Path=/; HttpOnly; SameSite=Lax
x-csrf-token: <64 hex chars>
```

```json
{"access_token":"","csrf_token":"<redacted>","expires_in":43200,"token_type":"session","user":{"id":6054,"role":"resident","username":"cosmic-star-6054"}}
```

Token values are redacted here; the session was revoked during cleanup.

| Attribute | Observed | Verdict |
|-----------|----------|---------|
| `HttpOnly` | present | PASS |
| `SameSite` | `Lax` | PASS |
| `Path` | `/` | PASS |
| `Secure` | **absent** | **FAIL** |
| `__Host-` prefix | absent | hardening gap |
| `Max-Age` / `Expires` | absent (browser-session cookie) | informational |

The `Secure` omission is unconditional in the source, not environment-specific:
`session_cookie()` in `src/server/auth_handlers.rs` is documented as a loopback
dev convenience ("no `Secure` flag so the browser stores it"), but the same
string is what the live HTTPS deployment sends. Two consequences worth stating:

1. A network attacker who can inject an HTTP response for the host can write or
   overwrite `session_id`; there is no `__Host-` prefix to prevent it.
2. On `*.onrender.com`, which is shared hosting, a cookie without the
   `__Host-` prefix can be set with `Domain=onrender.com` by another tenant,
   enabling cookie tossing/session fixation against this app. Not demonstrated
   here, but the mitigation is two lines: add `Secure` and use
   `__Host-session_id`.

Logout/deletion clears the cookie with the same missing flag:
`session_id=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0`.

### 4. Unauthenticated private endpoints - PASS

| Request | Status | Body |
|---------|--------|------|
| `GET /api/v1/locations/check-ins` | **401** | `{"error":{"code":"UNAUTHENTICATED","message":"Sign in required."}}` |
| `POST /api/v1/locations/check-ins` | **401** | same envelope |
| `GET /api/v1/locations/emergency` | **401** | same envelope |
| `POST /api/v1/locations/emergency` | **401** | same envelope |

This confirms the report's claim that check-ins and emergencies require
authentication, and that the 401 is returned before any body validation or
side effect.

### 5. Admin API authorization - PASS

| Request | Status | Body |
|---------|--------|------|
| `GET /api/v1/admin/overview` (no cookie) | **401** | `UNAUTHENTICATED` |
| `GET /api/v1/admin/users` (no cookie) | **401** | `UNAUTHENTICATED` |
| `GET /api/v1/admin/audit` (no cookie) | **401** | `UNAUTHENTICATED` |
| `GET /api/v1/admin/overview` (resident cookie) | **403** | `{"error":{"code":"FORBIDDEN","message":"Administrator role required."}}` |

The resident session was a real server-side session created by registration, so
the 403 is an authorization decision, not an authentication failure. Server-side
role enforcement is working.

### 6. Lighthouse on the login page

**URL:** `https://pinpoint-uj4y.onrender.com/`
**Lighthouse:** 12.8.2, Chrome 156.0.8078.47 headless, mobile emulation with
simulated throttling (default preset), fetch time `2026-11-18T08:50:15Z`. Desktop
preset run separately.

| Category | Mobile | Desktop |
|----------|--------|---------|
| Accessibility | **100** (1.00) | **100** (1.00) |
| Best practices | **96** (0.96) | **96** (0.96) |

Accessibility: all 13 weighted audits pass, including `color-contrast`,
`html-has-lang`, `document-title`, `label`, `button-name`, `link-name`,
`target-size` and `meta-viewport`; `aria-allowed-attr` and `image-alt` are not
applicable on this page. The login form is correctly marked up
with wrapping `<label>` elements for Email, Password and the optional
authenticator code; inputs use `autocomplete="username"`,
`autocomplete="current-password"` and `autocomplete="one-time-code"`.

Best practices: the only failing weighted audit is `errors-in-console`
(weight 1 of 28, hence 27/28 = 96). The single console error is a **401 from
`GET /api/v1/auth/me`**, which is the expected logged-out probe the page makes
to decide whether to show the session view. It is cosmetic for scoring, not a
defect, but it does cost the 4 points; suppressing the probe on the login route
or returning 204 would recover them.

Score caveats:

- `csp-xss` is `notApplicable` with no findings, so the strong CSP is **not**
  reflected in the 96; Lighthouse did not surface any CSP weakness.
- `has-hsts` is `informative` and scores 1 even though it reports "No HSTS
  header found" at severity High. The 96 therefore does **not** penalize the
  missing HSTS header.
- Chrome also logs two `verbose` DOM advisories that Lighthouse does not score:
  "Password field is not contained in a form" and "Password forms should have
  (optionally hidden) username fields". The first is real but limited to the
  hidden delete-account screen (`#delete-password` has no ancestor `<form>`);
  the visible login password is inside `#login-form`. The second is a
  Chrome-specific advisory; the form does provide `autocomplete="username"`.

### 7. Test account cleanup - PASS

- Registered `midterm2-audit-20261118@example.com` (user id `6054`, role
  `resident`).
- `DELETE /api/v1/users/me` with the session cookie, `X-CSRF-Token` and body
  `{"confirm":"DELETE","current_password":"..."}` returned:
  `HTTP/1.1 200 OK` and `{"message":"Account deleted."}`, with a clearing
  `Set-Cookie`.
- Post-deletion checks: `GET /api/v1/auth/me` with the old cookie -> **401**;
  `POST /api/v1/auth/login` with the same address -> **401**. The account and its
  session are gone.

### 8. Claims in the Midterm 2 report that need qualifying

| Report location | Claim as written | Observed | Suggested qualification |
|-----------------|------------------|----------|-------------------------|
| `Midterm2-Report.md:118` | "Every request goes through the same middleware order: security headers, session validation, ..." | Security headers are not middleware and are absent from all JSON/API responses. Only HTML and static assets get them via `web_handlers::secure()`. | "HTML and static asset responses are built with the security-header set; API responses use the same CSP/transport baseline but do not repeat the headers." Or add a real layer so the claim becomes true. |
| `Midterm2-Report.md:161` | "`HttpOnly` + `SameSite=Lax` + `Secure` cookies in production" | Live `Set-Cookie` is `session_id=...; Path=/; HttpOnly; SameSite=Lax` - no `Secure`, on HTTPS. The source has no production branch. | "`HttpOnly` + `SameSite=Lax` cookies; adding `Secure` and the `__Host-` prefix is outstanding production hardening." |
| `Midterm2-Report.md:173` | "a strict CSP" | Policy is strong but allows `style-src 'unsafe-inline'` (MapLibre) and `script-src 'wasm-unsafe-eval'` (SQLite WASM); no violation reporting. | Keep "strict CSP" but add the two intended relaxations and note there is no `report-to` yet. |
| `Midterm2-Report.md:241` | "unauthenticated check-ins/emergencies return `401`" | Confirmed exactly, GET and POST, both resources, same `UNAUTHENTICATED` envelope. | No change needed. |
| `Midterm2-Report.md:265` | "Live `/health`: version `2.6.1`, PostgreSQL connected" | Confirmed exactly. | No change needed. |
| `Midterm2-Report.md:303` | Evidence row "Security headers, CSP, same-origin assets -> `tests/assets.rs`, `web_handlers.rs`" | Accurate for assets and HTML; the tests do not cover API responses because no headers are emitted there. | Note the coverage boundary: asset/HTML only. |
| `Checklist.md:42-44` | Login page loads as `assets/01-login.png` | Page loads, title `Pinpoint — private offline map`, `#login-form` with Email/Password/Authenticator fields. | No change needed. |

Not claimed anywhere in the docs but relevant to the same section: there is no
HSTS header. If a reviewer asks "is transport locked down", the honest answer
today is "HTTPS + redirect, but no HSTS yet".

### 9. Reproduction

```bash
curl -i https://pinpoint-uj4y.onrender.com/health
curl -I https://pinpoint-uj4y.onrender.com/
curl -i https://pinpoint-uj4y.onrender.com/api/v1
curl -i https://pinpoint-uj4y.onrender.com/api/v1/sync-status
curl -i https://pinpoint-uj4y.onrender.com/api/v1/locations/check-ins
curl -i -X POST https://pinpoint-uj4y.onrender.com/api/v1/locations/emergency
curl -i https://pinpoint-uj4y.onrender.com/api/v1/admin/overview
```

Registration used a JSON body (`email`, `password`, `full_name`), then the
returned cookie and `X-CSRF-Token` were used for the resident 403 check and for
`DELETE /api/v1/users/me` with `{"confirm":"DELETE","current_password":"..."}`.

Lighthouse:

```powershell
$env:CHROME_PATH="<chrome-cache>\win64-156.0.8078.47\chrome-win64\chrome.exe"
npx.cmd --yes lighthouse@12 https://pinpoint-uj4y.onrender.com/ `
  --only-categories=accessibility,best-practices `
  --output=json --output-path=lh-login.json `
  --chrome-flags="--headless=new --no-sandbox --disable-gpu" --quiet
```

Add `--preset=desktop` for the desktop numbers. Raw reports were kept in the
session temp directory, not committed.

### 10. Not checked

- CSRF rejection on an unsafe request **without** a token, rate limiting, and
  lockout behavior (outside the requested scope; the successful deletion did
  prove a valid token is required and honored).
- TLS version/cipher suite and certificate chain (headers only were audited).
- Real screen-reader and keyboard-only passes; Lighthouse a11y is automated
  coverage only.
- Load or multi-replica behavior.

---

## native-today (originally reviews/native-today.md)

## Native Today screen review

**Checked:** 2026-11-18, branch `docs/midterm2`, HEAD `5285bc6b` ("[DOCS] midterm 2: report, demo script and slide deck").
**Scope:** `src/ui/today.rs`, `src/app.rs`, `src/api.rs`, `src/backend/mod.rs`, `src/backend/failover.rs`, `src/map.rs`; the web Today screen (`web/app/`) for parity.
**Method:** static review of the source at HEAD. No live backend, account or device; no build or test command was run in this read-only review. `tests/today.rs` and `tests/contract.rs` were read to confirm the intended contract.
**Verdict:** the owner-only API wiring and the happy-path refresh story are **correct**. The screen's error handling, draft handling and refresh independence are **not**: every Today action discards its error, the composer clears before the POST succeeds, and an unrelated refresh failure can stop Today from loading. A real screenshot of the native Today screen cannot be produced with the repository's tooling.

### Summary

| ID | Finding | Verdict |
|---|---|---|
| P1 | Owner-only endpoints; the client never supplies a user id | PASS |
| P2 | Session cookie on GET, CSRF on POST/DELETE | PASS |
| P3 | 24-hour trail window matches the server | PASS |
| P4 | Refresh after login, register, session restore and forced password change | PASS |
| P5 | Refresh after publishing a location | PASS |
| P6 | Refresh after note create/delete | PASS on the happy path (errors lost, F1) |
| P7 | Logout clears cached private data | PASS |
| P8 | Note ownership on delete; no existence leak | PASS |
| P9 | Map-centre happy path | PASS (latent risk, F10) |
| F1 | Today actions discard their errors; no feedback | FIX, High |
| F2 | Draft cleared before save; server limits not enforced locally | FIX, High |
| F3 | Fail-fast refresh and false empty states | FIX, High |
| F4 | 401 keeps private data; an in-flight refresh can cross accounts | FIX, High |
| F5 | Delete has no confirmation or undo | FIX, Medium |
| F6 | Photos are downloaded and cloned although never rendered | FIX, Medium |
| F7 | Lists truncate silently; no "show on map" for a note | FIX, Medium |
| F8 | Private trail is drawn on the map with no visibility toggle | FIX, Medium |
| F9 | Failover retries non-idempotent create and 4xx errors | FIX, Medium (failover builds) |
| F10 | Map centre is read without initialising the viewport | FIX, Low (defensive) |
| F11 | No repaint when a Today action finishes | FIX, Low |
| F12 | Today's tab and copy bypass the i18n registry | FIX, Low |

### PASS findings

#### P1 - The wire path is genuinely owner-only

- The client calls only the owner paths and never sends a user id: `get_location_history` `GET /api/v1/locations/history` (`src/api.rs:650-656`), `get_place_notes` `GET /api/v1/locations/notes` (`src/api.rs:658-664`), `create_place_note` `POST /api/v1/locations/notes` (`src/api.rs:666-688`), `delete_place_note` `DELETE /api/v1/locations/notes/{id}` (`src/api.rs:690-700`).
- The server requires `CurrentUser` and scopes every query by `cu.user_id`: history (`src/server/locations_handlers.rs:362-407`), notes (`:496-536`), delete (`:540-575`). A missing session returns 401; another user's note becomes `NOTE_NOT_FOUND` (`:549-571`).
- `tests/today.rs:77-119` proves Alice's trail is empty for Bob and unauthenticated reads are 401. `tests/today.rs:121-226` proves notes are owner-only, Bob's DELETE is rejected, and validation is enforced.
- No trail or note field appears in friend/share/kiosk payloads. Inside the client, `AppData.history/notes` (`src/models.rs:401-404`) is consumed only by Today (`src/ui/today.rs`) and the owner's map trail (`src/map.rs:434-458`).

#### P2 - Cookie and CSRF discipline

`src/api.rs:187-203` attaches the session cookie to every request and `X-CSRF-Token` only for unsafe methods. `tests/contract.rs:342-385` pins the method, path and CSRF header for history, notes, create and delete. PASS.

#### P3 - The 24-hour window is real

The server cuts at `Utc::now() - 24h` and filters `recorded_at >= cutoff` (`src/server/locations_handlers.rs:370-407`; the PostgreSQL query at `:372-376` does the same). The screen says "in the last 24 hours" (`src/ui/today.rs:33,56-62`), which matches the endpoint. The native copy correctly does not repeat the web's stronger "kept for 24 hours" claim (`web/app/index.html:330`): PostgreSQL actually retains seven days (`src/server/state/locations.rs:232-233,269-275`). That is a web/doc wording problem, not a native one.

#### P4 - Refresh after authentication is complete

- Login: `apply_signed_in` sets the Map screen, then `refresh_all` runs (`src/app.rs:656-667`).
- Register: `src/app.rs:700-711`.
- Persisted session restore: `src/app.rs:794-801`.
- Anonymous sign-in and recovery: `src/app.rs:817-823` and `:838-844`.
- Forced password change: refresh after the change (`src/app.rs:960-968`); if other sessions were revoked, the data is correctly reset and the user is signed out instead (`:949-959`).

PASS. The caveat is that `refresh_all` can stop before Today (F3).

#### P5 - Refresh after publishing a location

On success, `publish_location` refreshes friend locations, the caller's own location and Today (`src/app.rs:1255-1269`). A new trail point therefore appears without waiting for the 30 s poll. PASS.

#### P6 - Refresh after note create and delete

Both actions call `refresh_today` after the mutation (`src/app.rs:1046-1050`, `:1054-1057`), and the Today screen's Refresh button calls the same function (`src/ui.rs:861-863`). The refresh *call* is present and correctly scoped; its failure is lost (F1) and the draft is cleared too early (F2). PASS on the happy path.

#### P7 - Logout removes cached private data

`logout` replaces `AppData` with fresh data and returns to the Map (`src/app.rs:729-742`); `fresh_data` contains no history or notes (`src/app.rs:159-166`, fields in `src/models.rs:359-432`). The app lock and logout paths do not leave a persisted list in the keychain. PASS.

#### P8 - Deleting another user's note does not leak it

The PostgreSQL delete is `WHERE id=$1 AND user_id=$2`; both branches return `NOTE_NOT_FOUND` for a missing or foreign id (`src/server/locations_handlers.rs:549-575`). `tests/today.rs:158-177` covers Bob deleting Alice's note: rejected, Alice still sees one note. PASS.

#### P9 - The map-centre happy path is correct

The Map screen is the startup screen (`CurrentScreen` default at `src/app.rs:133-136`; state at `:209`). Drawing it calls `map::render_map_with` -> `ensure_viewport` (`src/map.rs:198-210`, `:20-38`), which seeds the centre from the first pin or Chișinău (`src/map.rs:14-17`). Today then uses that centre and displays it literally (`src/ui/today.rs:120`), and the server accepts the coordinate (`src/server/locations_handlers.rs:430-437`). PASS for the route a user can actually take; F10 covers the dependency on another screen.

#### P10 - Empty and signed-out states are present

The empty trail state is actionable ("Publish your location on the Map screen"), `src/ui/today.rs:50-54`. Signed-out users get the shared sign-in form, not the lists: `src/ui.rs:2010-2015`. PASS.

### FIX findings

#### F1 (High) Every Today action discards its error

`src/ui.rs:848-863` matches `CreateNote`, `DeleteNote` and `RefreshToday` with `let _ = app.…await`. The corresponding app methods never call `set_error` or `set_notice`: `refresh_today` `src/app.rs:1030-1037`, `create_place_note` `:1039-1052`, `delete_place_note` `:1054-1058`.

Consequences:

- Backend down, 401 or 400: pressing **Refresh** changes nothing and shows nothing. The only error text shown anywhere is one another path placed in the header (`src/ui.rs:1318-1323`).
- **Add note here** clears the composer and appears to work even when the POST failed (also F2).
- **Delete** appears to do nothing when the delete or the following refresh failed; the note stays visible.
- The manual refresh does not call `set_loading` (`src/ui/today.rs:44-46`), so there is no spinner. On a failover build `try_all` can spend about 63 s on one backend (4 attempts x 15 s timeout plus 0.5/1/2 s backoff) before giving up (`src/backend/failover.rs:68-106`, `src/api.rs:123-125`), during which the button looks dead.

Fix: handle the `Result` in `spawn_action` (or inside these three app methods), call `set_error` on failure and `set_notice` on success; wrap the manual refresh in `set_loading(true)` / `set_loading(false)`. `publish_location` already shows the intended pattern (`src/app.rs:1261-1278`).

#### F2 (High) The draft is cleared before the save succeeds, and the server limits are not enforced in the UI

`src/ui/today.rs:100-118` spawns the action and immediately clears `note_label` and `note_message` in the same frame. The request runs later. If it fails for any reason (offline, 401, validation, server error), the text is gone and no error appears (F1).

The composer also has no character limit (`src/ui/today.rs:84-97`). The server rejects labels over 120 characters and messages over 2000 (`src/server/locations_handlers.rs:444-455`), and the web enforces exactly those maxima (`web/app/index.html:363,366`). A long note is therefore rejected server-side after the UI has already discarded it.

There is no offline queue for notes: `PendingMutation` covers publish, friend requests, shares, check-ins, emergencies and password changes (`src/app.rs:12-45`), but not notes. Publishing has a queue (`src/app.rs:1271-1278`); notes do not.

Fix: add `char_limit`/a counter to both fields, validate locally, and clear the draft only after `create_place_note` returns `Ok` (keep or restore it on error). If the app is offline, keep the draft and say so.

#### F3 (High) An unrelated refresh failure stops Today from loading and produces false empty states

`refresh_all` returns immediately when friendships or shares fail (`src/app.rs:992-999`) and only then reaches `refresh_today` (`:1003-1005`). Today does not depend on either call. On the first login, one failing friends endpoint leaves history and notes empty until a manual Refresh; the screen then says "No points yet" / "No notes yet" (`src/ui/today.rs:50-54,129-131`) as though the fetches had succeeded.

`refresh_today` itself fetches sequentially with `?` (`src/app.rs:1030-1032`): if the notes request fails, a successful history response is discarded too.

The server hides database failures behind empty arrays: `unwrap_or_default()` for history (`src/server/locations_handlers.rs:371-379`) and notes (`:504-511`). A 200 response can therefore mean "query failed". The web has the same `.catch(() => [])` behaviour (`web/app/app.js:274-280`), so the false empty state is cross-client.

Fix: load friends, shares, history and notes independently instead of returning early across features; track a per-section loaded/error flag and render an error (with a Retry) instead of the empty state; return an error envelope on a database failure. Today's own Refresh already has the right scope (`src/ui.rs:861-863`).

#### F4 (High) Auth boundary: 401 keeps private data; an in-flight refresh can cross accounts

**Expired session.** `ApiClient::check` turns every non-2xx into a generic error (`src/api.rs:214-224`) and nothing clears the session or `AppData`. `refresh_all` only sets the error (`src/app.rs:1003-1005`); `is_signed_in` remains true because `data.user` is still set (`src/app.rs:380-382`). Today continues to render the cached trail and notes (`src/ui/today.rs:129-161`). The web explicitly hides the app and shows the login panel when `/auth/me` fails (`web/app/app.js:262-273`).

**Stale response.** `refresh_today` assigns its response unconditionally after the await (`src/app.rs:1030-1036`). If an auto-refresh cycle is in flight when the user logs out (`src/app.rs:729-742` resets `AppData`) and signs in to another account, the previous account's history/notes can be written into the new session. The loop checks sign-in only before the cycle (`src/app.rs:274-276`), not after the request. If the new session's refresh then fails at F3, the old account's private lists remain on screen.

Fix: detect 401, clear the session and private fields, and route to Login; capture the signed-in user id (or a generation counter) before the fetch and apply the result only if it still matches; ignore results that arrive after logout. This requires keeping the HTTP status or a typed error through `ApiClient::check`.

#### F5 (Medium) Delete has no confirmation or undo

`src/ui/today.rs:162-169` deletes on one click. The web asks `window.confirm("Delete this private note?")` (`web/app/app.js:487-489`). The server delete is permanent (`src/server/locations_handlers.rs:549-575`), and the button is a 44 pt touch target, so an accidental tap loses a private note.

Fix: an inline two-step confirm ("Delete" -> "Confirm delete") or a modal, matching the web's intent.

#### F6 (Medium) Every note's photo is downloaded and cloned although the native client never shows it

`get_place_notes` returns the full `PlaceNote`, including the base64 `photo` data URL (`src/api.rs:658-664`; model `src/models.rs:182-197`). `refresh_today` stores the whole list (`src/app.rs:1030-1035`). `draw_today_screen` clones both vectors on every frame (`src/ui/today.rs:19-28`), which copies every photo string, and then only checks `photo.is_some()` (`:155-160`). The default auto-refresh is every 30 s (`src/models.rs:248-250`), so all photos are re-downloaded on every cycle. The server caps one photo at 900,000 characters (`src/server/locations_handlers.rs:410-418`).

This is unnecessary mobile data and a per-frame allocation of up to roughly 0.9 MB per note with a photo; expect jank or memory pressure on Android with a photo-heavy account.

Fix: snapshot only the display fields plus `has_photo: bool`; do not clone the photo. Prefer a native list representation/query without the photo bytes (if the API changes, add a contract test), or cache notes and refresh on user action.

#### F7 (Medium) Silent truncation and no way to locate a note on the map

- Notes: `.iter().rev().take(24)` (`src/ui/today.rs:133`) hides every note older than the newest 24, with no count and no "load more". Those notes cannot be viewed or deleted from the native client. The web renders all notes (`web/app/app.js:432`) and offers **Show on map** plus note markers (`:456-466`, `web/app/map.js:505-529`).
- Trail: the caption reports `history.len()` (`src/ui/today.rs:56-62`) but the list renders only 24 (`:63`). With more than 24 points the "N point(s) ... newest first" line is misleading; "point(s)" is also unpolished (the web pluralises, `web/app/app.js:391`).
- Native has no **Show on map** for a note, and the egui map never draws note markers (only the trail is drawn, `src/map.rs:434-458`). A saved note can only be found by reading its coordinates.

Fix: show "latest 24 of N" or render all notes in the existing ScrollArea; add **Show on map** using `focus_map_at` (`src/ui.rs:692-701`); optionally draw note markers. Fix the trail caption to state the visible count.

#### F8 (Medium) The private trail is drawn on the map automatically; the web requires an explicit toggle

`src/map.rs:434-458` draws the trail whenever `state.history.len() > 1`, on every Map render. The web defaults `trailVisible` to false (`web/app/app.js:15-17`) and only draws after the user presses **Show trail** (`:410-415`, `:1112-1124`; `web/app/map.js:466-503`).

The data is owner-only, so this is not a friend-visible leak. It is still a change in the default exposure of a private trail (screen sharing, screenshots, a borrowed device) and a visible divergence from the web; the native UI offers no way to hide it.

Fix: add a trail visibility toggle (default off) persisted in prefs, or draw only after an explicit action.

#### F9 (Medium, failover builds) Non-idempotent creates and 4xx errors are retried

`FailoverBackend::try_all` retries every `Err` against all backends for `max_retries = 3` (`src/backend/failover.rs:68-106`; configured at `src/backend/mod.rs:373-375`), and `create_place_note` is included (`src/backend/failover.rs:543-561`). If an attempt times out after the server committed the insert, the retry creates a second private note; there is no idempotency key or client-generated note id.

A 400 validation error (for example the over-length message in F2) is also retried for four rounds with 0.5/1/2 s backoff and a 15 s timeout each (`src/backend/failover.rs:98-102`, `src/api.rs:123-125`) before the UI silently gives up. `delete_place_note` is retried too (`src/backend/failover.rs:563-571`); a repeated delete is harmless, but a `NOTE_NOT_FOUND` is retried needlessly.

Fix: do not fail over/retry non-idempotent POSTs, or send a client-generated idempotency key and dedupe server-side; treat 4xx as non-retryable. Add a failover test where the first attempt commits and then times out; the only failover test today constructs the pool (`src/backend/failover.rs:805-820`).

#### F10 (Low, defensive) Today reads the map centre without initialising it or guarding (0, 0)

`src/ui/today.rs:19-28` reads `map_center_lat/lon` raw. `AppData::default` is `0.0, 0.0` with `map_zoom = 0` (`src/models.rs:359-432`, fields at `:416-421`). `ensure_viewport` is the only code that turns that into Chișinău or the first pin (`src/map.rs:20-38`), and it is called from `render_map_with` (`src/map.rs:198-210`), not from Today.

This is currently safe in user flow: Map is the startup screen (`src/app.rs:133-136`) and is drawn before Today can be clicked (Today is a toolbar/menu item, `src/ui.rs:1346,1831`, gated at `:2010-2015`). There is no `pinpoint://today` deep link (`src/mobile/mod.rs:163-175`), and the compact map also calls `render_map_with` (`src/ui/map.rs:515-539`).

It is fragile: if Today is ever rendered first (a future deep link, a UI test/harness, a restored screen), the composer posts `(0.0, 0.0)`, which the server accepts as valid (`src/server/locations_handlers.rs:430-437`). The screen would show "Map centre: 0.00000, 0.00000" (`src/ui/today.rs:120`), so the value is visible but wrong.

Fix: call `crate::map::ensure_viewport` before reading, and disable **Add note here** until the viewport is initialised (or reject exactly 0, 0). Add "Pan the map first" to the hint (`src/ui/today.rs:98`), matching `web/app/index.html:372`.

#### F11 (Low) There is no repaint when a Today action finishes

`spawn_action` requests a repaint immediately after spawning (`src/ui.rs:781-1210`; the request is at `:1210`), but the spawned task does not request one when it finishes. `refresh_today`, create and delete update `AppData` later (`src/app.rs:1030-1058`). On a live backend the response usually arrives after that frame, so a manual Refresh or a newly created note may not appear until the next pointer/key event or the 30 s auto-refresh (`src/app.rs:248-279`). The map screen masks this with its tile-load repaint (`src/map.rs:137`); Today has no such loop.

Fix: clone the `egui::Context` into the spawned task and call `request_repaint()` when the action completes (a small wrapper around `spawn_action`).

#### F12 (Low) Today's tab and copy bypass the i18n registry

The tab label is the raw string `"Today"` in the desktop toolbar (`src/ui.rs:1346`) and the mobile tools list (`src/ui.rs:1831`). All copy in `src/ui/today.rs` is hardcoded English (`:30-33,42,50-62,84-98,100,120,127-130,155-159`). The surrounding shell uses `i18n::t` (`src/ui.rs:1377`), and there is no `TODAY` key in `src/i18n.rs` (grep: no matches). Switching language leaves this screen in English.

Fix: add `key::TODAY` and the handful of visible strings to the registry, or explicitly document Today as English-only in this build.

### Screenshot of the actual Today screen: not possible with this repo's tooling

There is no way to produce a **genuine** screenshot of the native Today screen with the committed tooling:

1. `--screenshot <PATH>` is not a framebuffer capture. After 120 frames it creates a synthetic 1200x800 RGB gradient and saves that (`src/ui.rs:1717-1738`), then closes the window. It never shows the UI. `docs/DEPLOYMENT.md:364` calls the flag a "capture", which overstates what the code does.
2. The screenshot run always starts on `CurrentScreen::Map` (`src/app.rs:133-136,209`), does not sign in, and has no `--screen`/deep-link option (`src/main.rs:89-119`). Today is only reachable by clicking its tab after a real sign-in (`src/ui.rs:1346,2010-2015`).
3. There is no native UI test harness. `tests/today.rs` drives only the Axum router; `tests/contract.rs` drives only the HTTP client. `Cargo.toml` has eframe, not `egui_kittest`.
4. Browser tooling can capture the web Today page, not the egui window.
5. The existing assets cannot stand in: `docs/midterm2/assets/06-native.png` is the native Map screen, signed out, and its tab strip predates the Today tab (there is no Today tab in that image; compare `src/ui.rs:1344-1357`). `docs/midterm2/assets/03-today.png` and `04-notes.png` are the web client (web email chrome and MapLibre map), not the native screen.

A real capture would require running the desktop binary on an interactive Windows desktop against a live/loopback backend, signing in with a test account that has two published points and one note, clicking **Today**, and using an OS-level window capture (for example Win+Shift+S). That needs a live account and data, writes an artifact outside this review, and is not available in this environment; it was not attempted.

### Not verified here

- Runtime behaviour against a live or loopback backend; no account, no seeded points/notes, no Android device or emulator.
- `cargo fmt --all -- --check`, clippy, build and tests were not run; this was a static review under the read-only constraint. The two test files above were read, not executed.
- Visual layout/overflow on narrow screens (the list and composer were reviewed in code only).
- Web client behaviour beyond the Today/notes sections used for parity.
---

## offline (originally reviews/offline.md)

## Offline demo verification - Midterm 2

**Verdict: FAIL for the 5:30 offline step as written.** The live app shell is
served from the service-worker cache, but a real network cut plus reload lands
on **Sign in**; the signed-in map and the in-app search box are not available.

**The offline data path itself passes.** With the network genuinely cut, the
installed Moldova pack is read from OPFS, PMTiles range requests return `206`,
and the local SQLite search index returns eight results for "Balti", including
Bălți. The standalone pack manager renders Moldova tiles from OPFS.

**The corrected no-reload path also passes.** Keeping the already signed-in
page open, then cutting the network, gives eight local "Balti" results in the
real app search box and keeps the map on the installed pack. This is the
recommended demo sequence (see §6.1); the only extra step is to clear the
search field before typing the offline query.

Tested on 18 November 2026 against `https://pinpoint-uj4y.onrender.com`
(`/health` returned `{"database":"connected","mode":"postgres","status":"healthy","version":"2.6.1"}`).

---

### 1. What was tested

- Reused an existing OPFS profile instead of downloading 220 MB again. No
  install button was clicked in this run. The profile contained
  `moldova-20261116`, installed at
  `2026-11-17T20:15:55.010Z`, with the three live manifest files:
  - `moldova.pmtiles` - 93,172,399 bytes
  - `moldova-search.sqlite` - 6,770,688 bytes
  - `moldova-valhalla.tar` - 120,319,488 bytes
  - total: **220,262,575 bytes** (the manifest's own sum).
- Registered a fresh throwaway email account through the UI
  (`pinpoint-offline-review-1794992138533@example.invalid`) and deleted it at
  the end. Three more throwaway accounts were used for the no-reload and
  diagnostic runs; all were deleted. A direct login request for every test
  email now returns `401 INVALID_CREDENTIALS`.
- Did **not** press Directions offline. No route or `place-directions` control
  was touched after going offline.
- Did not test friend/sharing flows; they are outside this review.

The profile and screenshots are temporary artifacts, not committed:

- Run directory:
  `%TEMP%\opencode\pinpoint-verify\offline-review-20261118-105116`
- Profile copy (reused OPFS pack):
  `...\offline-review-20261118-105116\profile`
- Main script: `%TEMP%\opencode\offline-review.mjs`
- Timing script: `%TEMP%\opencode\offline-timing.mjs`
- Cleanup script: `%TEMP%\opencode\offline-cleanup.mjs`
- Machine-readable evidence: `report.json`, `cleanup.json`, `timings.json`,
  `module-check.json`, `warm-final.json` in the run directory.

---

### 2. Results

| Check | Result | Detail |
|---|---|---|
| Live app root loads | PASS | `Pinpoint - private offline map` in 199 ms |
| Throwaway email registration | PASS | submit to app panel in 8,928 ms |
| Existing OPFS pack is recognised | PASS | Moldova `moldova-20261116`, 220,262,575 bytes, 3 files |
| "Choose a map" card after install | PASS | `#offline-map-banner`, `#offline-map-download` and `#map-empty-state` all hidden |
| Online map canvas | PASS | 1440 × 940 CSS px, SW controlling |
| Online search "Balti" | PASS | 8 results in 2,549 ms |
| Online reload keeps the session | PASS | app panel visible, pack still listed |
| App root is cached by the SW | PASS | `caches.match("/")` returned a 200 `basic` response |
| Offline navigation loads a document | PASS | 164 ms; title `Pinpoint - private offline map` |
| **Signed-in app survives an offline reload** | **FAIL** | `#login-panel` visible, `#app-panel` hidden |
| `/api/v1/auth/me` during that load | expected failure | `net::ERR_FAILED` (no cached API response; `/api/` is excluded from `sw.js`) |
| PMTiles Range from OPFS while offline | PASS | `206`, 65 bytes, magic `PMTiles` |
| SQLite Range from OPFS while offline | PASS | `206`, 16 bytes, magic `SQLite format 3` |
| Offline search engine | PASS | 8 hits in 55-61 ms; first hit Bălți at 47.7624, 27.9286 |
| App's own `getOfflineSearch` wrapper | PASS | 8 hits in 80 ms with the network cut |
| Standalone offline map from OPFS | PASS | `Moldova - offline vector tiles`; SW `networkFetches: 0` |
| Warm app, no reload: search after the cut | PASS | 8 results in the real `#search-results` list; field must be cleared first |
| Account deletion | PASS | UI returned `Account deleted.`; login API returned 401 for all test emails |

Offline error log from the failing step:

```text
failed request: https://pinpoint-uj4y.onrender.com/api/v1/auth/me  net::ERR_FAILED
#login-panel visible, #app-panel hidden
navigator.serviceWorker.controller = https://pinpoint-uj4y.onrender.com/sw.js
```

The page gives no offline explanation: `#status` is empty and the login form
looks like a normal signed-out reload.

Why this happens:

- `web/app/app.js` (initial boot, around lines 1182-1191) calls
  `GET /api/v1/auth/me`; on any failure it shows `#login-panel` and hides
  `#app-panel`.
- `web/sw.js` deliberately does not cache `/api/` responses (`cacheable` in
  `serveShell` excludes `url.pathname.startsWith("/api/")`).
- Therefore the service worker can serve the HTML/JS/CSS shell and the OPFS
  pack, but it cannot reconstruct the session from the network. A real
  offline reload is a login screen, not the map.

**Important test trap:** `page.setOfflineMode(true)` (the same page-level CDP
network condition DevTools uses) applies to the page target; it does not by
itself guarantee that the service worker's network access is cut. A page-only
"offline" reload can therefore pass for the wrong reason. That is not evidence
that the demo works without a connection. This review cut the network for the
whole browser with a dead forward proxy
(`--proxy-server=http://127.0.0.1:1 --proxy-bypass-list=<-loopback>`), so the
service worker's own network fetches failed too.

---

### 3. Timings

| Step | Time |
|---|---|
| Live root load (warm Render instance) | 199 ms |
| Register -> app panel | 8,928 ms |
| Online search "Balti" (first local SQLite open) | 2,549 ms |
| True offline navigation from SW cache | 164 ms |
| Offline SQLite open + `search("Balti", 8)` | 55-61 ms |
| Offline manager ready (`window.__offlineDemo.ready`) | 296 ms |
| Offline Moldova map ready (`window.__offlineMapReady`) | 215 ms |
| Recenter to Chișinău + tiles loaded | 418 ms |

The first search is the slow one because it loads the 6.8 MB SQLite index and
the SQLite WASM engine. Later searches in the same page are local and fast.

---

### 4. Exact steps and selectors

All steps used Puppeteer 25.16 with Chrome for Testing 156.0.8078.47, headless,
viewport 1440 × 1000. The profile was copied from the prior offline run.

```powershell
$env:NODE_PATH="$env:TEMP\opencode\node_modules"
node %TEMP%\opencode\offline-review.mjs <run-dir>
```

The warm-page check and the timing check are separate scripts in the same
temporary directory (`offline-warm-final.mjs`, `offline-timing.mjs`).

#### 4.1 Online setup

1. `page.goto("https://pinpoint-uj4y.onrender.com/")`.
2. Clear the profile's old session:
   `const cdp = await page.createCDPSession(); await cdp.send("Network.clearBrowserCookies");`
   then `page.reload()` and wait for `#login-panel:not(.hidden)`.
3. Click `#register-toggle`; fill `#register-email`, `#register-name`,
   `#register-password`; click `#register-form button[type=submit]`; wait for
   `#app-panel:not(.hidden)`.
4. Read the pack with the app's own module:
   `const { listPacks } = await import("/app/offline.js"); await listPacks();`
5. Check the installed state:
   - `#offline-map-banner` has class `hidden`
   - `#offline-map-download` has `hidden = true`
   - `#map-empty-state` has class `hidden`
6. Search online to warm the search modules: click `#search-input`, type
   `Balti`, press `Enter`, wait for `#search-results button.result`.
7. Reload online once and wait for `#app-panel:not(.hidden)`; check
   `navigator.serviceWorker.controller` and
   `caches.match("/")` (both present).

#### 4.2 Real offline reload

1. Close the browser, keep the same profile.
2. Relaunch with
   `--proxy-server=http://127.0.0.1:1 --proxy-bypass-list=<-loopback>`.
   Requesting a dead proxy fails every network request, including fetches made
   by the service worker.
3. `page.goto("https://pinpoint-uj4y.onrender.com/")` with a 60 s timeout.
   The navigation is served from the SW cache in 164 ms.
4. Wait 6 s. Check `#login-panel` / `#app-panel`; the observed state is
   `login=true`, `app=false`. The failed request is
   `GET /api/v1/auth/me -> net::ERR_FAILED`.

#### 4.3 Offline pack checks (no UI needed)

Run in the page context with the network still dead:

```js
const { listPacks, openPack } = await import("/app/offline.js");
const packs = await listPacks();                       // Moldova, 220262575 bytes

const pm = await fetch("/offline-packs/moldova/moldova.pmtiles", {
  headers: { Range: "bytes=0-64" },
});
const pmBytes = new Uint8Array(await pm.arrayBuffer()); // 206, "PMTiles"

const sq = await fetch("/offline-packs/moldova/moldova-search.sqlite", {
  headers: { Range: "bytes=0-15" },
});
const sqBytes = new Uint8Array(await sq.arrayBuffer()); // 206, "SQLite format 3"

const { openSearch } = await import("/map-assets/search.js");
const engine = await openSearch({
  sqliteUrl: "/offline-packs/moldova/moldova-search.sqlite",
});
const hits = engine.search("Balti", 8);                 // 8 local hits
```

The ASCII query `Balti` is enough; the index folds diacritics and returns
`Bălți`. The app's own wrapper was checked too:

```js
const { getOfflineSearch } = await import("/offline-search.js");
const search = await getOfflineSearch();                 // 80 ms
const hits = search.search("Balti", 8);                  // 8 local hits
```

#### 4.4 Offline map render

1. Navigate to `/app/offline-demo.html` (precached by the SW).
2. Wait for `window.__offlineDemo.ready === true`.
3. `window.__offlineDemo.open("moldova")`; wait for
   `window.__offlineMapReady === true`.
4. Recenter: `window.__offlineDemo.map.getMap().jumpTo({ center: [28.8638, 47.0105], zoom: 12 })`;
   wait for `map.loaded() && map.areTilesLoaded()`.
5. The status is `Moldova - offline vector tiles`. SW stats:
   `packRequests: 14`, `pack206: 13`, `pack200: 1`, `pack404: 0`,
   `pack416: 0`, `shellCacheHits: 30`, `networkFetches: 0`,
   `offlineFallbacks: 1`.

The manager's left manifest panel still says Monaco because the standalone
demo boots with the Monaco fixture selected; the map status and the
"Installed on this device" row say Moldova. That is a cosmetic demo quirk, not
an app failure.

#### 4.5 Warm-page no-reload path (the recommended correction)

An additional throwaway account was used for this check.

1. Register and wait for `#app-panel:not(.hidden)` and the map canvas.
2. Warm the local search engine with the app's wrapper:
   `const { getOfflineSearch } = await import("/offline-search.js"); await getOfflineSearch().search("Balti", 8);`
3. Cut the network for both the page and the service-worker target:
   `page.setOfflineMode(true)` plus
   `Network.emulateNetworkConditions({ offline: true, ... })` on the
   `service_worker` target. The app's probe
   `fetch("/api/v1/auth/me", { cache: "no-store" })` failed with
   `TypeError: Failed to fetch`. The whole-browser dead-proxy run in §4.2 is
   the definitive network-cut test; this run checks the no-reload UI path.
4. Clear the search field (`Ctrl+A`, `Backspace`), type `Balti`, press `Enter`.
5. The app stayed signed in and returned eight results:
   `Bălți | BALTI | BALTI | Baltika | Bălți Oraș | Bălți Oraș | Metan Bălți | AUTO MALL Bălți`.
   `fetch("/offline-packs/moldova/moldova.pmtiles", { headers: { Range: "bytes=0-64" } })`
   still returned `206`.
6. Restore the network and delete the account.

The warm app screenshot shows the already-rendered map, centred on Chișinău
rather than the Monaco fixture, so the installed Moldova pack is the active
source. New tile reads after the cut were proved separately by the standalone
manager recenter (§4.4) and the `206` PMTiles probe; the warm-page run did not
pan the app map.

Do not skip step 4. The field is not cleared automatically after a search; an
earlier run that reused the field submitted `BaltiBalti` and returned
"No places found near here." Clear it before the offline query.

#### 4.6 Cleanup

1. Relaunch online with the same profile.
2. Sign in with the throwaway email/password (the session cookie is a browser
   session cookie and did not survive the browser restart).
3. Open the drawer if needed (`#drawer-toggle`), scroll to `#account-card`,
   click `#account-card details.danger-zone summary`.
4. Type `DELETE` into `#delete-confirm`, type the password into
   `#delete-password`, click `#delete-account`; accept the browser `confirm`.
5. Wait for `#login-panel:not(.hidden)`; status is `Account deleted.`.
6. A separate login request returns `401 INVALID_CREDENTIALS`.

---

### 5. Screenshots

All paths are under
`%TEMP%\opencode\pinpoint-verify\offline-review-20261118-105116\shots\`.

| File | What it shows |
|---|---|
| `01-login.png` | Fresh login page after clearing the reused profile's cookie |
| `02-registered-map.png` | Throwaway account signed in; Moldova pack installed; map canvas |
| `03-online-search.png` | Online "Balti" search with eight results |
| `04-online-warm.png` | Online reload; signed in; pack still installed |
| `05-true-offline-reload.png` | **The failure:** real offline reload lands on Sign in |
| `06-offline-demo-map.png` | Offline standalone manager rendering Moldova tiles from OPFS |
| `07-delete-account-form.png` | Delete-account confirmation form |
| `08-account-deleted.png` | `Account deleted.` and the login panel |
| `12-warm-debug-offline-search.png` | Negative control: same cut, field became `BaltiBalti`; "No places found near here." |
| `13-warm-offline-search-final.png` | **The fix:** warm signed-in page, network cut, eight local "Balti" results in the real app |

The key pair is `05-true-offline-reload.png` (the app gate fails) and
`13-warm-offline-search-final.png` (the no-reload demo path works).

---

### 6. Corrections for `Demo-Script.md`

#### 6.1 The offline step cannot use a reload

Replace the current §5:30 steps 1-3:

```text
1. In A: DevTools -> Network -> Offline -> reload.
2. The app shell loads, the installed Moldova map renders, and search
   Bălți returns local results.
3. Do not press Directions here - offline web routing is not implemented.
4. Go back online.
```

with a version that does not destroy the session:

```text
1. Stay on the already signed-in map page in A. Do not reload after going
   offline.
2. DevTools -> Network -> Offline (or disable Wi-Fi for a real network cut).
3. Clear the search field (Ctrl+A, Backspace), type Balti, press Enter.
   The local index returns the Bălți results.
4. Pan/zoom: the installed Moldova tiles are read from OPFS.
5. Do not press Directions here - offline web routing is not implemented.
6. Go back online.
```

This corrected sequence was verified with the page and service-worker targets
set offline: the real app stayed signed in and `#search-results` returned
eight rows, starting with Bălți. The field must be cleared first; reusing the
old query submitted `BaltiBalti` and gave "No places found near here." The
0:30 route step already searches Bălți, which also warms the local search
engine; keep that step before the offline step.

The reload is not a shell-cache problem. The shell is cached and loads in
164 ms; the app then calls `/api/v1/auth/me`, which has no offline response,
so it deliberately shows the login panel. "Load the app twice online" in the
fallback section does not fix this. Either remove the reload from the script,
or change the app so an established session can boot offline (cache a minimal
user record for offline display, or add an explicit "offline session" state;
keep all server-side authorization as it is). A code change needs a new test
and a re-run of this check.

The 3-minute cut has the same problem: its step 4 says
`A: offline reload + search Bălți (30 s)`. Change it to "A: stay on the
signed-in page, go offline, clear the search field, search Bălți".

Also replace the fallback "Offline reload fails: load the app twice online
before going offline so the service worker and OPFS are warm" with: "An
offline reload shows the login screen because `/api/v1/auth/me` is not cached;
do not reload - use the no-reload sequence above."

#### 6.2 The pack size: doc is right, the live UI is still wrong

The live manifest is **220,262,575 bytes** (about 220 MB). The current
`Demo-Script.md` expected-values row already says "Moldova installed in web
OPFS (~220 MB); native pack 138.5/204 MB", so that row needs no change; the
native pack was not tested here.

The live web UI still advertises the old size:

- `web/app/index.html` labels `Install Moldova (139 MB)` and
  `Download map (139 MB)` -> 220 MB.
- Any slide or README text that still says 139 MB / 204 MB for the **web**
  pack.

The web manifest includes all three files, including the 120,319,488-byte
`moldova-valhalla.tar`. The web client has no offline routing path, so the
web install downloads 120 MB that it does not use. Either drop the tar from
the web catalog (the map+search install would be about 100 MB) or keep it and
label the button 220 MB. The profile's storage estimate was
**225,798,620 bytes** (about 226 MB) including the shell cache, so
"~220 MB pack / ~226 MB browser storage" is the accurate web wording.

#### 6.3 Keep "do not press Directions offline"

This is correct. The review did not exercise Directions offline. The offline
pack contains a Valhalla tar, but the web client has no offline routing path
wired to it.

#### 6.4 Pre-flight: A must have the pack installed

The current one-time setup says "Choose a map in both profiles: **Use online
map**, or install **Moldova**". The 5:30 offline step assumes an installed
Moldova pack. If A chose "Use online map", there is no OPFS pack and the
offline step cannot work. Change the pre-flight to require Moldova in A
(or start from a profile with the pack already installed); the online map is
fine for B or for the online segment only.

---

### 7. Bottom line

- **Offline map data and offline place search: PASS.** OPFS + service-worker
  Range serving work with zero network fetches; "Balti" returns eight local
  results in 55-80 ms, including through the app's own `getOfflineSearch`
  wrapper.
- **Offline demo as scripted with a reload: FAIL.** A real network cut makes
  the app show the login panel, so the map and search box are not reachable.
  The DevTools-only page emulation that hides this must not be used as proof.
- **Corrected no-reload demo: PASS.** With the warm signed-in page left open
  and the page/service-worker targets set offline, the app stayed signed in,
  and the real search box returned eight Bălți rows. Use this sequence and clear
  the search field first. Fixing the offline boot path would be the only way
  to keep the reload version.

---

## proofread (originally reviews/proofread.md)

﻿# Proofread - Midterm 2 package

**Checked:** 2026-11-18 11:10 +02:00, branch `docs/midterm2`, HEAD `5285bc6b`
plus uncommitted edits. Code at tag `v2.6.1` (`345aa37f`); live `/health`
returned `{"database":"connected","mode":"postgres","status":"healthy","version":"2.6.1"}`.
**Scope:** `Midterm2-Report.md`, `Demo-Script.md`, `Presentation.md`,
`README.md`, `slides.html`; cross-checked against `src/`, `tests/`, `web/`,
the live service, GitHub Actions and the existing reviews in this folder.
**Method:** read-only. I re-ran the library harness (`328` tests), the named
integration suites, `node web/app/test/sharing-ui.mjs` (17/17), live `/health`,
a live OSRM query, and the GitHub Actions API. The offline findings reuse the
live network-cut evidence in `reviews/offline.md`; the APK findings reuse
`reviews/artifact.md`.
**Line numbers** are from the snapshot above. The files are being edited in
parallel, so re-anchor against the quoted text, not the number alone.

**Verdict:** the consent core is accurate and the prose is much improved, but
the package is **not submission-ready**. The demo script cannot show B's
location because B never publishes one; the advertised offline reload fails
under a real network cut; the docs deny an Android background-sharing feature
that ships in v2.6.1; the public privacy page says the opposite of the report;
and two author placeholders remain.

---

### P0 - blocks the demo or the submission

#### P0.1 B has no location or trail, so the consent and phone steps fail

**Files/lines:** `Demo-Script.md:25-31`, `:35`, `:69-70`, `:80-81`, `:106`,
`:115`; `README.md:45-47`; `slides.html:305-311`; `Presentation.md:165-171`.

**Current text**

- `Demo-Script.md:25` "Seed the new screens in A:" and `:26` publishes A's two
  points. B never publishes anything.
- `Demo-Script.md:69-70` "In Window A ... Point at B's exact
  `47.0245, 28.8322`".
- `Demo-Script.md:35` "Phone ... sign in as B, open the Today tab once";
  `:106` "open the Today tab and show the trail and a text note."
- `Demo-Script.md:115` expects "B exact location `47.0245, 28.8322`".

**Why it is wrong**

`GET /api/v1/locations/friends` only returns users who have a published
`pinpoint_locations` row (`src/server/locations_handlers.rs:576-607`).
Registration creates no location (`src/server/auth_handlers.rs:174-268`).
`47.0245, 28.8322` is A's second seeded point, not B's. In the current script A
sees nothing at `2:00`, and B's phone Today tab is empty at `6:30`.

**Correction (smallest complete fix)**

In `Demo-Script.md` section 1, add to the seed block:

```text
- In B: Map -> publish 47.0245, 28.8322 (this is the point A will see).
```

Then change `:35` and `:106` to use A on the phone, because A owns the
two-point trail and the photo note:

```text
8. Phone: install the 2.6.1 APK, sign in as A, open the Today tab once.
...
1. On the phone: open the Today tab and show A's trail and text note.
```

Update `Presentation.md:170-171` from "B's account" to "A's account".
Update `slides.html:311` to "Close on the phone Today tab (signed in as A)".
If B must be on the phone, seed B with two points and a text note as well and
change every expected value to B's actual point. Do not leave the A coordinate
labelled as B's.

#### P0.2 The offline reload step fails under a real network cut

**Files/lines:** `Demo-Script.md:95-98`, `:132-133`, `:145`;
`Midterm2-Report.md:265-266`, `:295`, `:312`; `slides.html:293`, `:310`;
`Presentation.md:145`, `:156`.

**Current text**

- `Demo-Script.md:95` "In A: DevTools -> Network -> Offline -> reload." and
  `:96` "The app shell loads, the installed Moldova map renders, and search
  Bălți returns local results."
- `Demo-Script.md:132-133` "Offline reload fails: load the app twice online
  before going offline so the service worker and OPFS are warm."
- `Midterm2-Report.md:265-266` "Offline web: 7/7 manual assertions (Moldova
  install, offline reload, offline map, offline search)".
- `slides.html:293` "install · reload offline · map · search" and `:310`
  "A: offline reload + search Bălți."

**Why it is wrong**

A real network cut plus reload lands on **Sign in**, not the map: the boot path
calls `GET /api/v1/auth/me`, and `web/sw.js` deliberately does not cache
`/api/` responses. This was reproduced with a whole-browser dead proxy in
`reviews/offline.md:3-11,61-95,240-271`. `page.setOfflineMode(true)` can hide
the bug because the service worker still reaches the network for `/auth/me`;
that is a false positive, not an offline demo. The "load twice online" fallback
does not fix a reload.

**Correction**

Replace `Demo-Script.md:95-99` with a no-reload sequence:

```text
1. Stay on the already signed-in map page in A. Do not reload after going
   offline.
2. DevTools -> Network -> Offline (or disable Wi-Fi for a real network cut).
3. Pan/zoom: the installed Moldova tiles render from OPFS.
4. Search Bălți -> the local index returns the results.
5. Do not press Directions here - offline web routing is not implemented.
6. Go back online and reload.
```

Replace `:132-133` with:

```text
- **Offline reload fails:** the app returns to Sign in because
  `/api/v1/auth/me` is not cached. Use the no-reload sequence, or sign in again.
```

Change `:145` to "A: offline map + search (no reload)".

Change the report's `:265-266` to:

```text
- Offline web: offline pack, map and search pass on an already signed-in page;
  a true offline reload lands on Sign in (known gap). Transcript in
  `reviews/offline.md`.
```

Change `:295` "offline reload + search" to "offline map + search (no reload)";
change `:312` "offline 7/7" to "offline map/search pass; reload gap".
In `slides.html`, change `:293` to "install · offline map · offline search"
with result "pass*" and a footnote "reload returns to Sign in", and remove
"reload" from `:310`. In `Presentation.md`, change the "7/7 offline" claims to
"offline map/search pass; reload gap". Do not call the reload a 7/7 pass.

#### P0.3 The public privacy policy and the native Profile screen deny the trail

**Files/lines:** `web/privacy.html:12`, `:18`, `:27`, `:37`, `:39`, `:48`,
`:53-55`; `src/ui/profile.rs:201`, `:213`.

**Current text**

- `web/privacy.html:12` "Effective 16 November 2026 · Version 1.5.0".
- `:18` "no location history".
- `:27` "Overwritten by the next publish; no history stored".
- `:37` "No location history: the server stores only the latest publish."
- `:39` "No friend data sent to OpenStreetMap. Only your own searches, routes
  and map tiles reach the OSM services."
- `:48` "Location is latest-only."
- `:53-55` "there is no location history".
- `src/ui/profile.rs:201` "Location is latest-only; no history is kept."
  `:213` "Location is latest-only; no history is stored."

**Why it is wrong**

v2.6.1 stores a private 24-hour trail (24 hours returned, pruned to 7 days on
the next publish: `src/server/locations_handlers.rs:361-407`,
`src/server/state/locations.rs:232-277`) and private notes. The native Profile
screen contradicts the native Today screen. The policy also says no friend data
reaches OSM, but the explicit "Navigate to friend" action sends the friend's
received coordinates as the route destination (`src/ui/map.rs:360-404`,
`src/ui/route.rs:752-770`). The report now handles this correctly at
`Midterm2-Report.md:170-175`; the public page still says the opposite.

**Correction**

Update `web/privacy.html` to v2.6.1 and add a row:

```text
| Private 24-hour trail | Owner-only points published manually or by the opt-in
Android interval service | 24 hours visible; pruned to 7 days on the next publish |
```

Replace the "no location history" statements with "latest location plus an
owner-only 24-hour trail". Replace the OSM sentence with:

```text
No friend list, account data or trail is sent to OpenStreetMap. A search sends
only the query; a route sends only the endpoints being routed. If you choose
"Navigate to friend", that friend's received coordinates are the route
endpoint.
```

Add trail and notes to the erasure list at `:78`. Change
`src/ui/profile.rs:201,213` to "Latest location plus your private 24-hour trail
(pruned to 7 days); no always-on tracking unless you start Android background
sharing." This is outside the five named files, but it invalidates the report's
privacy claims and the login page links to it.

#### P0.4 Author placeholders remain

**Files/lines:** `Midterm2-Report.md:6` (`**Author:** [Your name]`);
`Presentation.md:21` (`I'm [name]`); `Midterm2-Report.pdf` page 1 still prints
`[Your name]`. `Q-and-A.md:236` still contains the instruction "Edit this
answer to match your actual contribution."

**Correction:** put the real author name in the report Markdown, the speaker
notes, and the report PDF; remove the editing instruction from the Q&A answer.
Regenerate the PDF after the change. A submitted report with a bracketed
placeholder looks unfinished.

---

### P1 - factual contradictions and overclaims

#### P1.1 Presentation still quotes the native pack size for the web OPFS install

**File/line:** `Presentation.md:110-111`.

**Current:** "Moldova is about 139 megabytes to download and 204 megabytes
installed; the web client stores it in OPFS..."

**Why:** the web manifest has three files: 93,172,399 B PMTiles + 6,770,688 B
search SQLite + 120,319,488 B Valhalla tar = **220,262,575 B (220.3 MB)**
(`web/app/packs/moldova.json`, served by `src/server/offline_handlers.rs:40-49`
and downloaded in full by `web/app/offline.js:599+`). The 138.5/204 figures are
the native two-file catalog (`web/catalog.json:11-33`). The report, demo
expected values and slide 7 already use 220 MB; Presentation is the outlier.

**Correction:**

```text
The offline pack is a published artifact, not a mock. The web OPFS pack is
about 220 MB (93 MB map, 7 MB search index, 120 MB routing graph); the native
pack is 138.5 MB transfer / 204 MB installed. The web client stores it in OPFS
and the service worker serves it with range requests.
```

The slide 7 caption is already correct at `slides.html:233`; align the speaker
notes with it.

#### P1.2 The docs say "no background tracking", but Android ships opt-in background sharing

**Files/lines:** `Midterm2-Report.md:170-171`, `:330-331`, `:357-360`;
`Demo-Script.md:162`; `Presentation.md:186`, `:202-203`; `slides.html:333`;
`Q-and-A.md:72-76`; `Handout.md:72`.

**Current:** "It does not store continuous background tracking." "No
continuous background tracking. The trail records explicit publishes, not a
24/7 GPS trace." "There is no 24/7 background GPS and no background upload."
Next step: "Add a background-location design..."

**Why it is wrong:** v2.6.1 has an Android-only, user-started foreground
service that publishes the current location every 15-3600 seconds while the app
is in the background: `src/ui/profile.rs:134-180` ("Background sharing",
Start/Stop, interval), `android/.../PinpointLocationService.java:17-22,65,119`,
and `src/platform.rs:532-538,924-960`. It publishes through
`app.publish_location`, so each fix becomes a trail point. It is opt-in, has a
persistent notification, and can be stopped. It is not "always on by default",
but the absolute "no background upload" and "explicit publishes only" claims
are false.

**Correction (turns a denial into a consent feature):**

Add a scope row:
```text
| Background sharing | Android-only opt-in foreground service; publishes the
latest location every 15-3600 s with a persistent notification and stop
control; each publish is a trail point | Live (Android) |
```

Change the limitation to:
```text
**No always-on tracking by default.** The Android client has an opt-in
foreground service that publishes on an interval while running, with a
persistent notification and a stop control; each publish is a trail point.
Web and desktop do not run it.
```

Change `Demo-Script.md:162` to "No always-on tracking by default; Android
background sharing is opt-in, notified and stoppable. The trail records manual
or interval publishes." Change Presentation `:186` and `:202-203` and slide
`:333` the same way. Change Q&A `:72-76` and Handout `:72`. Replace next step 8
with "Harden the existing Android background sharing (retention, consent copy,
visible indicator, battery/doze behavior, physical-device test)."

#### P1.3 Report next step 7 contradicts its own CI evidence

**File/line:** `Midterm2-Report.md:357`.

**Current:** "Fix the macOS installer test race and make all CI jobs
deterministic."

**Why:** the v2.6.1 CI runs (`44265766973`, `44265793804`) show the `rust` job
failing at `Dependency vulnerability audit (cargo-audit)`; `client-macos`,
`wasm` and `release-windows` pass. The report's own 6.4 says this at `:276-279`.
There is no macOS `offline_install` failure in those runs. `audit.toml` records
nine advisories as accepted risk, but the audit job still fails; "accepted"
does not make CI green.

**Correction:**

```text
7. Resolve the dependency audit: RUSTSEC-2026-0543 (chrono) and the other
   accepted advisories must be fixed, pinned or wired into the audit job's
   ignore list, then re-run CI. The macOS job passes on v2.6.1.
```

If a separate macOS flake is still reproducible, cite the failing run;
otherwise remove the macOS claim. Align `Presentation.md:187-188` and
`slides.html:334`: "The audit job is red; nine advisories are documented as
accepted risk in `audit.toml`, but the job still fails." Do not imply CI is
green.

#### P1.4 The offline 7/7 verification is contradicted by the live test

See P0.2. The specific count claims to change are
`Midterm2-Report.md:265-266`, `:312`; `slides.html:293`;
`Presentation.md:145`, `:156`. The current evidence supports "offline map and
search pass", not "offline reload passes".

#### P1.5 "14/14" is internally contradicted and the 9/9 / 7/7 counts do not match their lists

**Files/lines:** `Midterm2-Report.md:251-256`, `:262-266`;
`Presentation.md:145`, `:153-155`; `slides.html:284`.

**Current:** "14/14 functional checks passed ... The only failed assertion was
the script's expected version string." "Live web UI: 9/9 ... (seven items
listed)." "Offline web: 7/7 ... (four items listed)."

**Why:** a run with a failed assertion is not clean 14/14; the report's own
bullet list in 6.2 has nine bullets, not 14; the UI parenthetical lists seven
checks for a 9/9 count; the offline parenthetical lists four checks for 7/7
and the reload item is false (P0.2). The 24/24 v2.5.2 number is also
unarchived at `:256`, though it is now labelled as such.

**Correction:**

```text
Latest live run on v2.6.1: 14 functional checks were run; one separate harness
assertion failed because it expected 2.6.0 while the server returned 2.6.1.
The transcript is not archived. The earlier v2.5.2 run reported 24/24, also
unarchived.
```

Then either list all nine UI checks and all seven offline checks, or drop the
counts and say "manual checks, transcript not archived". A count that does not
match its list is weaker evidence than no count. On the slide, use "14 checks"
rather than "14/14" and add a footnote "one version-string assertion failed".

#### P1.6 Session revocation is only immediate on one replica

**Files/lines:** `Midterm2-Report.md:164-165`; `Presentation.md:231`.

**Current:** "Sessions are revocable; 'sign out everywhere' and password changes
invalidate them."

**Why:** `get_session` returns a locally cached session without re-reading
Postgres (`src/server/state/sessions.rs:107-116`), and `converge` refreshes
users/friendships/shares/locations but not sessions (`src/server/mod.rs:131-145`).
A logout-all or password change on replica A can leave a session cached on
replica B valid until its idle timeout. This was already recorded in
`reviews/report-security-factcheck.md:32`.

**Correction:** scope the sentence to the single-process demo and add a
limitation:

```text
In the single-process demo, logout, logout-all and password changes revoke
sessions immediately. Across replicas, a session cached by another replica can
survive until its idle timeout; this is a known convergence gap.
```

#### P1.7 "Append-only audit" and "PII-free reports" are overstated

**Files/lines:** `Midterm2-Report.md:85`, `:200-201`.

**Current:** "append-only audit"; "User-initiated PII-free reports".

**Why:** the admin API has no audit update/delete route, but account erasure
deletes rows where the erased user was the actor or anonymises them
(`src/server/state/users.rs:278`, `:300-302`). Diagnostic reports store the
reporter's numeric id and public handle when signed in
(`src/server/diagnostic_handlers.rs:114-123`), so they are pseudonymous, not
literally PII-free.

**Correction:**

```text
| pinpoint_diagnostic_reports | User-initiated pseudonymous reports (public
handle + numeric id; no email, IP, coordinates or device id) | Admin triage |
...
| pinpoint_admin_audit | Append-only through the admin API; erasure deletes or
anonymises the actor's rows | Read-only audit |
```

#### P1.8 The 7-day retention table is still written as a guaranteed window

**File/line:** `Midterm2-Report.md:197`; also `:170-171`.

**Current:** "7 days; 24 hours returned."

**Why:** the PostgreSQL delete runs only when the same user publishes again
(`src/server/state/locations.rs:269-276`); there is no scheduled sweep, and the
in-memory path does not prune at all. The scope table at `:80` already says
"pruned to 7 days on the next publish", but the data table does not.

**Correction:**

```text
| pinpoint_location_history | Owner-only trail points | 24 hours returned; rows
older than 7 days are pruned on the next publish (no scheduled sweep; the
in-memory store does not prune) |
```

Then change `:170-171` from "7 days retained" to "7-day retention target,
pruned on publish". In `Demo-Script.md:87`, change "kept for 24 hours" to
"shown for 24 hours and pruned to 7 days on my next publish"; the web copy at
`web/app/index.html:330` and the `03-today-card` screenshot say the same
24-hour-only claim and should be updated.

#### P1.9 Same-origin and loopback-only HTTP are broader than the code

**Files/lines:** `Midterm2-Report.md:177-178`.

**Current:** "plain HTTP is only accepted for loopback development" and "The
web client is same-origin."

**Why:** `src/api.rs` accepts plain HTTP for hosts explicitly listed in
`PINPOINT_ALLOW_PLAINTEXT_HOSTS` as well as loopback. The CSP allows
`https://tiles.openfreemap.org` for the opt-in basemap, so "same-origin" is true
for app assets/API/OSM proxies, not for every request. `reviews/report-security-factcheck.md:73-75`
has the detail.

**Correction:**

```text
Plain HTTP is accepted for loopback and for hosts explicitly listed in
`PINPOINT_ALLOW_PLAINTEXT_HOSTS`; production relies on the TLS terminator. The
app assets, API and OSM proxies are same-origin; the opt-in online basemap
loads OpenFreeMap tiles directly. No third-party scripts or trackers are
loaded.
```

#### P1.10 "24 test binaries" is imprecise

**Files/lines:** `Midterm2-Report.md:222`; `Presentation.md:143`, `:150`;
`slides.html:283`; `Handout.md:84`.

**Current:** "328 unit tests and 24 test binaries."

**Why:** under `cargo test --locked` there are 23 test executables (the
`pinpoint-offline-index` binary is feature-gated behind `offline-build`), plus
the doc-test harness; 24 is the number of test-capable Cargo targets. The
library count of 328 is correct (I re-ran `cargo test --lib -- --list`).

**Correction:** say "328 library tests and 24 test targets (13 binary targets,
10 integration suites and the library; `pinpoint-offline-index` is
feature-gated)" or "23 test binaries plus doc-tests". Do not say "24 binaries"
without the composition.

#### P1.11 "Offline-first maps" overclaims the product

**File/line:** `Midterm2-Report.md:69`.

**Current:** "**Offline-first maps.** A country pack can be installed
on-device..."

**Why:** the app is online-first; the pack is optional, and the demo itself says
the online basemap is opt-in and the offline pack is the alternative
(`Demo-Script.md:59-60`). "Offline-first" suggests offline is the default.

**Correction:** "**Offline-capable maps.** A country pack can be installed
on-device..." or "**Optional offline maps.**"

#### P1.12 The photo-note screenshot does not show a photo; the native screenshot does not show Today

**Files/lines:** `Midterm2-Report.md:310`; `Presentation.md:118`;
`slides.html:252-253`, `:264-265`, `:272`.

**Current:** the report cites `assets/04-note-card.png` as evidence for
"Private text/photo notes"; the slide alt says "Private photo note on the map";
the caption says "Photo downscaled in the browser..." The native caption says
"Today tab with the trail and text notes."

**Why:** the current `04-note-card.png` shows the "Cafe" label, the message, the
map, the coordinates and the action buttons - but no photo. `web/app/app.js:443-448`
renders a photo when `note.photo` exists; this note has none. The
`06-native.png` is the v2.6.0 desktop shell, signed out, with an empty offline
map; its tab strip predates the Today tab (see `reviews/native-today.md:188-198`).
The slide implies the screenshot shows the v2.6.1 Today screen.

**Correction:** either add a real photo to the note and recapture
`04-note-card.png`, or change the alt/caption to "Private note card (text); the
photo path is covered by `tests/today.rs` and the browser check, not this
screenshot." For the native slide, change the caption to "v2.6.0 desktop shell
(signed out); the v2.6.1 Today tab is not pictured", or capture a real native
Today screenshot with an OS-level window capture. `05-mobile.png` is the web
mobile view, not the APK; it shows the fake handle `@lively-forest-5583` and the
old "139 MB" label, so do not use it as a native fallback without redaction and
a label.

#### P1.13 The web still has the "stale dot looks live" problem the report opens with

**File/lines:** `Midterm2-Report.md:52-53`, `:64-65`; compare
`src/models.rs:326-336`, `src/map.rs:712-733`, `web/app/app.js:382-384`.

**Current:** the problem section says stale data looks live; the "Honest state"
goal only covers expired/paused/revoked shares.

**Why:** the native map has a live/fresh/stale/dead badge; the web friend list
shows only name, coordinates and precision, no timestamp or freshness state.
A web user still sees an old dot with no age. This is a missing limitation, not
a code bug the docs can ignore.

**Correction:** add to section 9:

```text
**Web freshness.** The native map labels a friend location live/fresh/stale/dead
(`src/models.rs:326-336`); the web friend-locations list shows only the
coordinates and precision, with no age or badge (`web/app/app.js:382-384`). The
web still has the stale-dot problem described in section 1.
```

Add "add the freshness badge to the web friend list" to next steps.

#### P1.14 Check-ins and emergencies are native/API-only; the scope table omits that

**File/lines:** `Midterm2-Report.md:24-25`, `:159-160`.

**Current:** the abstract lists check-ins and emergencies; the delivered-scope
table has no safety row; the demo does not show them.

**Why:** the main web app has no check-in or emergency tab; the native client
has Trips and Emergency screens (`src/ui/trips.rs`, `src/ui/emergency.rs`), and
the API routes exist. A reader may assume the web demo covers them.

**Correction:** add a scope row:

```text
| Safety | Owner-scoped check-ins and emergency alerts (API plus native Trips
and Emergency screens); the main web app has no check-in or emergency tab |
Live (native/API) |
```

Add one line to section 9: "The main web app has no check-in or emergency tab;
those flows are native/API-only. The kiosk web client is a prototype, not part
of this demo." This matches `reviews/wiki-alignment.md:48-56`.

#### P1.15 The route numbers are stale and over-specified

**Files/lines:** `Demo-Script.md:34`, `:56`, `:114`; `README.md:46`.

**Current:** "136.4 km / 2 h 04", "34 steps, 2 alternatives".

**Why:** a live OSRM query for the same Chișinău -> Bălți endpoints now returns
**138.1 km / 2 h 07 / 36 steps / 2 routes** (one alternative), and OSRM data
changes over time. The UI shows the turn list, not a step count, and the
alternatives panel lists both routes, so "2 alternatives" is off by one. The
native offline screenshot is a different engine (134.4 km / 1 h 38), which
should be labelled as such.

**Correction:** use "about 136-138 km / 2 h 04-2 h 07; verify on the morning of
the demo" and remove the exact step/alternative counts, or say "the turn list
and the GPX/KML/GeoJSON buttons are the evidence". In `README.md:46`, use the
same range. In the report traceability `:311`, label `08-route.png` as the
native local-routing screenshot, not the web OSRM result.

---

### P2 - missing caveats and evidence gaps

#### P2.1 The demo double-toggles "Show trail"

`Demo-Script.md:27-29` has the presenter press **Show trail** in pre-flight;
`:85` then says "press **Show trail**" again. If the page was not reloaded, the
button now reads **Hide trail**, so the second press hides the line. Change
`:85` to "confirm the trail is visible (the button should read **Hide trail**;
if it reads **Show trail**, press it)". The parenthetical at `:28` is also
wrong: the web client draws the trail only after **Show trail** and with at
least two points, not merely because points exist.

#### P2.2 "Kept for 24 hours" is a privacy disclosure mismatch

`Demo-Script.md:87` says "it is kept for 24 hours"; the database keeps 7 days
and prunes on publish. The web copy at `web/app/index.html:330` and the
`03-today-card` screenshot repeat the 24-hour claim. Use "shown for 24 hours;
pruned to 7 days on the next publish" in the demo, the web copy and any
recaptured screenshot. This is the same issue as P1.8, but it is user-facing
copy, not just the report table.

#### P2.3 The README's screenshot-rebuild section is not reproducible

`README.md:53-59` points at
`%TEMP%\opencode\today-ui-check.mjs` and
`today-ui-live.mjs` "on the author's machine; they are not committed". An
assessor cannot rerun this, and the absolute path exposes a local username.
Either commit sanitized scripts under `docs/midterm2/tools/` with `.invalid`
accounts, or replace the section with "Screenshots are archival, captured
18 November 2026; the capture scripts use temporary profiles/test accounts and
are not committed." Rename "Rebuild the screenshots (optional)" to "Screenshot
provenance" in the second case. Also narrow `README.md:3` "Everything needed"
accordingly.

#### P2.4 README and demo claim "no shared passwords in the repository"

`README.md:50-51` and `Demo-Script.md:8-9` say there are no shared passwords in
the repository. `tests/live_api.rs:1-12` still documents the removed Go API and
`alice@example.com / DemoPass123!` demo seed; even though the test is
`#[ignore]`d, the literal claim is false. Narrow it to "no shared live
credentials; test fixtures use `.invalid` accounts", and clean up the stale
`tests/live_api.rs` and `tests/contract.rs` headers that still refer to the Go
backend (`tests/contract.rs:3-8`).

#### P2.5 README's `start` command is Windows-only

`README.md:25-27` uses `start docs\midterm2\slides.html`. The project is
multiplatform; say "Open `docs/midterm2/slides.html` in any browser (on Windows,
`start ...`)."

#### P2.6 Presentation title slide says "live URL" but the deck has no URL

`Presentation.md:17-18` says the slide 1 visual includes "v2.6.1; live URL";
`slides.html:127-134` has no URL (only slide 13 at `:358`). Either add
`pinpoint-uj4y.onrender.com` to the title meta or remove "live URL" from the
speaker-note visual.

#### P2.7 Presentation's CSRF sentence is too broad

`Presentation.md:96` says "every unsafe request carries a CSRF token". The
session middleware checks CSRF only when a session cookie is present
(`src/server/mod.rs:84-102`); login and registration have no session and no
CSRF token. Say "every authenticated unsafe request" or "every unsafe request
made with a session". Slide `:215` says "Session-bound CSRF token on every
unsafe method"; the same qualification applies.

#### P2.8 "Account deletion purges both" is ambiguous

`Presentation.md:232` lists three things (latest location, trail, notes) and
then says "account deletion purges both". Say "purges all of it: profile,
friendships, shares, locations, trail, notes, check-ins, emergencies and
sessions."

#### P2.9 "Phone widgets" is the wrong term

`Demo-Script.md:136` "**Phone widgets:** the release APK is the ARM build."
There are no widgets in the demo; this is a phone-install note. Change to
"**Phone install:** the release APK is the universal ARM build
(`arm64-v8a` + `armeabi-v7a`). Test one tap before the talk..."

#### P2.10 Exact coordinates are rounded in the UI

`Midterm2-Report.md:308` says "Exact coordinates are not rounded" and
`Demo-Script.md:115` expects four decimals. The server payload is unrounded
(`tests/location_consent.rs:630-677`), but the web list formats with
`toFixed(4)` (`web/app/app.js:383`) and the native lists use 4-5 decimals
(`src/map.rs:374`, `src/ui/today.rs:64`). Add "the server preserves full
precision; the UI displays 4-5 decimals" to the traceability row and the demo
expected value. Otherwise a reviewer may think "exact" is a 4-decimal grid.

#### P2.11 The native screenshot is v2.6.0 and the README calls the set "current"

`README.md:19` says "Current screenshots"; `Midterm2-Report.md:400-401` says
the native screenshot is the v2.6.0 theme build. Align: "Screenshots (v2.6.0 /
v2.6.1); the native shot is the v2.6.0 shell." Also `README.md:55` says the
screenshots came from "the live web app and the native map harness"; the report
says "demo environment". Pick one provenance sentence and use it in both.

#### P2.12 The slide's native screenshot does not show the feature the caption claims

This is the same asset issue as P1.12, but specifically for
`slides.html:264-265,272`: the image is a signed-out v2.6.0 shell with an empty
offline map, while the caption says "Map-first desktop shell" and "Today tab".
Either capture the real v2.6.1 Today screen or say "v2.6.0 shell; the v2.6.1
Today tab is not pictured." The `06-native.png` image also shows "No friends
yet" and no map tiles, so "map-first" is not visually evidenced.

---

### P3 - style, grammar and AI-slop patterns

These are not blockers; they are the lines that read as generated or
over-rehearsed.

1. **`Presentation.md:126` "the personal, on-device-feeling side of the map"** -
   "on-device-feeling" is not idiomatic. Change to "the private, personal side
   of the map - not a social feed."
2. **Repeated "X, not Y" antithesis.** The pattern is used at
   `slides.html:150` ("A share is a decision, not a friendship"), `:167`
   ("One Rust core, three clients..."), `:229` ("A country pack, not a mock"),
   `:280` ("Evidence, not claims"), `:324` ("Explicit edges, honest next
   steps"), `:356` ("Privacy is the product"), and `Presentation.md:214`
   ("privacy can be the product, not a settings page"). Keep the core rule
   ("friendship is not consent") and the closing line; cut "not a mock" and
   vary the rest. The prose is otherwise free of the usual "delve/robust/
   leverage/seamless" vocabulary - the tic is structural, not lexical.
3. **`slides.html:229` and `Presentation.md:110` "not a mock"** is defensive;
   no one claimed a mock. Say "a published country pack" once.
4. **`Presentation.md:32` "genuinely useful"** - cut "genuinely"; it adds
   nothing.
5. **`slides.html:161` "No arrow is the default."** Cryptic. Say "Sharing the
   other way is not implied."
6. **`slides.html:167` "One Rust core, three clients"** is also an overclaim:
   the web client is vanilla JS, not the Rust core. Say "One consent contract,
   three client surfaces" or "One Rust core for native, one web client."
7. **`Presentation.md:135` "The signed 2.6.1 APK ships arm64 and armeabi-v7a"**
   - the signature covers the APK; the ABIs are the packaged native libraries.
   Say "The 2.6.1 APK packages native libraries for arm64-v8a and armeabi-v7a
   and is v2/v3-signed."
8. **"honest" motif.** "Honest state" (`Midterm2-Report.md:64`), "honest
   freshness state" (`:51`), "honest next steps" (`slides.html:324`) - one is
   enough. This is a minor repetition, not a factual issue.
9. **`README.md:26` / P0.4 placeholders** are covered above; they are the
   most visible grammar problem in the package.

---

### Cross-file notes (outside the five named files)

These are not edits to the five files, but they contradict the package and
should be fixed before the defence:

| File:line | Problem | Fix |
|---|---|---|
| `web/privacy.html:12,18,27,37,39,48,53-55` | v1.5.0 policy says no history and no friend data to OSM; false for v2.6.1 | Rewrite as P0.3; bump version/date |
| `src/ui/profile.rs:201,213` | Native Profile says "no history is stored" | Say latest + private 24h trail, pruned to 7 days |
| `Q-and-A.md:72-76` | "no 24/7 background GPS and no background upload" | Android opt-in interval service exists; rewrite as P1.2 |
| `Q-and-A.md:236` | "Edit this answer to match your actual contribution." | Replace with the final answer |
| `Handout.md:72` | "No continuous background tracking" | Same background-sharing caveat |
| `Handout.md:83-85` | 14/14, 9/9, 7/7 offline reload | Align with P1.4/P1.5 |
| `Checklist.md:60` | "Offline reload and search" | Use the no-reload sequence |
| `tests/live_api.rs:1-12` | Header still describes the removed Go API and demo seed accounts | Mark legacy/delete, or rewrite for the Rust API |
| `tests/contract.rs:3-8` | Header still describes the Go server | Update to the Rust wire contract |

The `reviews/` folder is correctly listed in `README.md:18` as supporting
evidence, not submitted prose. If the examiner reads it, note that
`reviews/proofread.md` (this file) is the copy-level review; the deeper
fact-checks are `reviews/artifact.md`, `reviews/report-security-factcheck.md`,
`reviews/report-evidence-factcheck.md`, `reviews/offline.md`,
`reviews/native-today.md` and `reviews/deck-qa.md`.

---

### What I verified, and what I did not

- **Verified:** `cargo test --lib` reports 328 tests; the named suites report
  10/2/11/11/17/1/1; `node web/app/test/sharing-ui.mjs` reports 17/17; live
  `/health` is 2.6.1 with PostgreSQL; APK size/versionCode/ABIs/signature match
  `reviews/artifact.md`; CI run 44265793804 has `rust` failing at cargo-audit
  and `client-macos` passing; live OSRM returns 138.1 km / 2 h 07 / 36 steps;
  the Android background service is in the v2.6.1 tag; `04-note-card.png` has
  no photo; `06-native.png` has no Today tab.
- **Not re-run:** a new authenticated two-account live run, the 9/9 UI and 7/7
  offline runs, or a physical APK install. The existing reviews cover those;
  the offline review's network cut is the strongest evidence that the reload
  step fails.
- **Not edited:** no source, code, asset or other doc was changed. This is the
  only file written.

*Snapshot 2026-11-18 11:10 +02:00. Re-anchor line numbers after further edits;
the quoted text is the stable reference.*


---

## report-evidence-factcheck (originally reviews/report-evidence-factcheck.md)

## Report evidence fact-check - `Midterm2-Report.md`

**Checked:** 2026-11-18, branch `docs/midterm2` (HEAD `5285bc6b`).
**Report revision checked:** working tree at 10:58 (19,405 B), after an edit that landed while this review was running.
**Code under test:** `345aa37f` (v2.6.1). `git diff 345aa37f..HEAD -- src tests Cargo.toml Cargo.lock android web` is empty, so the built test harness and the source line numbers below apply to the report's tree.
**Live system:** https://pinpoint-uj4y.onrender.com
**Method:** read-only source inspection, GitHub REST API, live unauthenticated GETs, and the already-built Rust test harness. No accounts were registered and the full `cargo test --locked` gate was not re-run; CI job steps and the built harness were used instead.

**Status key**

- **PASS** - the claim is supported by the cited evidence.
- **WRONG** - the claim is contradicted by the cited evidence; replace it.
- **OVERSTATED** - partly true but broader or more precise than the evidence, or it conflates two things.
- **UNVERIFIED** - no repository or live artifact can establish it either way (typically a self-reported manual run). Not evidence of failure, but not evidence of the claim either.

Tally: **45 PASS, 3 WRONG, 4 OVERSTATED, 5 UNVERIFIED** across 57 checked claims.

> **Changes during review.** The report was edited at 10:58 while this review ran. The earlier draft claimed `Secure` cookies and login/registration rate limiting; the current text (lines 161-167 and 327-332) correctly says the server does **not** set `Secure`, has no HSTS or `__Host-` prefix and has no per-IP server-side rate limit. Those two issues are therefore **fixed in the current text** and are not counted as errors below. Re-check the affected rows if the report changes again.

---

### 1. Version, release and APK

| # | Claim (report line) | Evidence | Verdict | Correction |
|---|---|---|---|---|
| 1 | Version 2.6.1 and release `v2.6.1` (lines 4, 9, 30) | `Cargo.toml:3` `version = "2.6.1"`; GitHub release `v2.6.1` exists, published `2026-11-18T08:28:49Z`, not draft/prerelease | PASS | - |
| 2 | Live `/health` reports 2.6.1 and PostgreSQL connected (lines 270, 388-389) | Live body: `{"database":"connected","mode":"postgres","status":"healthy","version":"2.6.1"}` | PASS | - |
| 3 | APK `pinpoint-android-2.6.1.apk`, 13,632,525 B (line 266) | GitHub release asset exactly 13,632,525 B; `docs/midterm2/reviews/artifact.md:32-41` confirms byte-identity and SHA-256 `402b5c76...abc2e` | PASS | - |
| 4 | `versionName` 2.6.1, `versionCode` 20601 (line 267) | `aapt dump badging` in `artifact.md:51`: `versionCode='20601' versionName='2.6.1'`; formula at `android/app/build.gradle.kts:14-17` gives `2*10000+6*100+1` | PASS | - |
| 5 | `arm64-v8a` + `armeabi-v7a` (lines 85, 267) | `artifact.md:56` native-code line and `artifact.md:63-72` ZIP listing show exactly those two ABIs and no x86/x86_64 | PASS | - |
| 6 | Signed with the Pinpoint release key, cert SHA-256 `2b326ca1...e7e49` (lines 268-269) | `artifact.md:74-98`: `apksigner verify` v2 and v3 true, exit 0, signer certificate SHA-256 exactly `2b326ca140f5d34ac61672fb3a5ec2596ced91f9a2fd618d50b52fe89dea7e49` | PASS (wording) | The quoted digest is the **certificate** digest, not the RSA key digest. Say "release certificate (SHA-256 ...)"; the public-key digest is `621a338d...` (`artifact.md:124-128`). |
| 7 | Screenshots are from deployed v2.6.0/v2.6.1; native shot is the v2.6.0 theme (lines 394-395) | Images exist, and `docs/midterm2/reviews/deck-qa.md:114-121` confirms the 6 referenced images load, but PNGs carry no version metadata | UNVERIFIED | Attach capture metadata, or change to "Screenshots from the demo environment; version not embedded in the images." |

### 2. Feature matrix, architecture and security claims

| # | Claim (report line) | Evidence | Verdict | Correction |
|---|---|---|---|---|
| 8 | Identity: registration, login, TOTP, opaque sessions, sign-out everywhere, password change, deletion (line 75) | Routes `src/server/mod.rs:254-281`; Argon2id `src/security/password.rs:1-9`; 32-byte session ids `src/security/session.rs:237-240`; tests `tests/contract.rs`, `tests/auth_password.rs`, `tests/account_delete.rs` | PASS | - |
| 9 | Friends by exact handle; "emails are not searchable" (line 76) | `lookup_user` is exact username and requires auth (`src/server/users_handlers.rs:173-198`). The admin-only `GET /api/v1/users/search` matches username, **email** and full name (`src/server/users_handlers.rs:409-430`) | OVERSTATED | Replace with "Request by exact handle; handles are public, and emails are not searchable by other residents." |
| 10 | Sharing consent sheet with friend, precision, duration, summary, active/paused/expired/revoked (line 77) | `tests/location_consent.rs` 10 tests; `web/app/test/sharing-ui.mjs` passes 17/17 (run below); `src/ui/share_sheet.rs` | PASS | - |
| 11 | Publish manual or GPS; friend reads only an active, unexpired, owner-created share (line 78) | Web geolocation `web/app/map.js:391-395`; native `GpsProvider` `src/platform.rs:160-230`; friend filter `src/server/locations_handlers.rs:576+`; `tests/location_consent.rs:79` | PASS | - |
| 12 | Private 24-hour trail; 7-day server retention (lines 79, 195) | 24 h cutoff `src/server/locations_handlers.rs:361-370`; `DELETE ... recorded_at < now-7d` runs on each publish `src/server/state/locations.rs:269-274` | PASS (qualified) | Retention is lazy, not a scheduled purge. Say "pruned to 7 days on the next publish"; an inactive account keeps older rows until it publishes again or is deleted. |
| 13 | Notes: JPEG/PNG, downscaled in browser, bounded to 675 KB, owner-only (line 80) | Server accepts data URLs up to 900,000 base64 chars (about 675,000 decoded bytes) `src/server/locations_handlers.rs:450-465`; browser caps 8 MB input, 1024 px and JPEG 0.82 `web/app/app.js:498-512`; owner-only tests `tests/today.rs` | PASS (qualified) | The 675 KB limit is server-enforced and decoded-size based; the browser downsizes but does not verify the encoded size. Say "server-enforced, about 675 KB decoded". |
| 14 | Map: OpenFreeMap basemap, OSM search, OSRM driving directions, saved/recent places and routes (line 81) | `web/app/map.js:3` OpenFreeMap Liberty; live `/map/search?q=Chisinau&limit=1` returns Chișinău; live `/map/route?...mode=driving` returns 200 with a 138.1 km route; `/map/capabilities` returns `{"modes":["driving"],...}`; `web/app/nav.js:92-223` saved/recent places and recent routes | PASS | - |
| 15 | "Moldova pack (139 MB transfer, 204 MB installed)" in the same row as OPFS install (line 82) | Native region catalog `web/catalog.json`: 93,172,399 + 45,338,586 = **138,510,985 B** transfer (138.5 MB) and 93,172,399 + 110,858,815 = **204,031,214 B** installed (204.0 MB). Live web OPFS manifest `/offline/packs/moldova/manifest.json`: 93,172,399 + 6,770,688 + 120,319,488 = **220,262,575 B** transfer (220.3 MB) | OVERSTATED | The row conflates the native pack with the web pack. Replace with: "Moldova native pack: 138.5 MB transfer / 204.0 MB installed; web OPFS pack: 220.3 MB (93.2 MB PMTiles + 6.8 MB search SQLite + 120.3 MB Valhalla tar)." |
| 16 | "Romania pack in the catalog" (line 82); "Moldova and Romania are published from pinpoint-maps" (lines 25-26) | Romania **is** published upstream (`data-romania-20261117-44139439624` release exists). But `web/catalog.json` has only Moldova; `web/app/offline-catalog.js` has Monaco + Moldova only; live `/map/catalog` returns only Moldova | WRONG | Replace with: "Romania data is published from `pinpoint-maps` but is not yet in either client catalog (`web/catalog.json`, `web/app/offline-catalog.js`); only Moldova and the Monaco test fixture are listed." |
| 17 | Account: active sessions with revoke, display name, diagnostics, delete (line 83) | Session routes `src/server/mod.rs:263-268`; display name `web/app/app.js:194+`; diagnostics `src/server/diagnostic_handlers.rs`; deletion test `tests/account_delete.rs` | PASS | - |
| 18 | Admin: role-gated overview/users/diagnostics/append-only audit; demo needs DB promotion (line 84) | Admin router `src/server/mod.rs:303-330`; `require_admin` in handlers; no update/delete audit route; `pinpoint-admin --promote-email` `src/bin/admin.rs:14-32,115-130` | PASS | - |
| 19 | Clients: web, desktop, Android APK, native map server, v2.6.1 (line 85) | Bins in `Cargo.toml`; APK verified above; native map server `src/map_server.rs:121-163` and `src/mobile/map_server.rs:162-279` | PASS | - |
| 20 | Native Today note list labels a photo attachment and points to web (lines 87-89) | `src/ui/today.rs:155-160`: "Photo attached (view it in the web client)." | PASS | - |
| 21 | "No demo accounts and no seeded pins are shipped; every account is registered through the public flow" (lines 34-35) | No seeded users/pins: `Store::new` starts empty and migrations have no user inserts. But an admin-only `POST /api/v1/users/` can create accounts (`src/server/users_handlers.rs:57-63`) | OVERSTATED (minor) | Replace "every account is registered through the public flow" with "no seeded accounts; demo accounts are registered through the public flow". |
| 22 | "One Rust codebase with three client surfaces: a web client, a desktop client, and an Android build" (lines 21-22) | The shipped web UI is vanilla JS/MapLibre/PMTiles (`web/app/index.html`, `web/app/app.js`, `web/app/map.js`). The Rust `pinpoint-web*` bins are native stubs: `src/bin/pinpoint-web.rs:1-25` prints "pinpoint-web (native stub)" and the wasm entry is empty. The report's own architecture diagram says "vanilla ES modules + MapLibre/PMTiles" | OVERSTATED | Replace with: "One repository: a Rust/Axum API and Rust native client (eframe/egui, also built for Android), plus a vanilla-JS/MapLibre/PMTiles web client served by the same Rust server. The Rust `pinpoint-web*` bins are native stubs for the wasm compile check, not the shipped web UI." |
| 23 | Argon2id hashes, opaque 256-bit sessions (lines 161-162) | `src/security/password.rs:1-9`; 32 random bytes `src/security/session.rs:237-240` | PASS | - |
| 24 | Current text: no `Secure`, no `__Host-`, no HSTS (lines 165-167) | `src/server/auth_handlers.rs:27-31` sets only `Path=/; HttpOnly; SameSite=Lax`; `session_id` has no `__Host-` prefix; live `/` sends no `Strict-Transport-Security` header | PASS (fixed in 10:58 edit) | - |
| 25 | CSRF token bound to the session, echoed in `X-CSRF-Token` on unsafe methods (lines 162-163) | `src/server/mod.rs:76-111`; `tests/contract.rs:88-114` (`unsafe_requests_send_csrf_double_submit`) | PASS | - |
| 26 | Current text: login locks after five failures; no per-IP server-side rate limit (lines 164-167) | `src/server/auth_handlers.rs:95-124` (5 failures -> 15 min lock); `RateLimiter` is explicitly **client-side** (`src/security/rate_limit.rs:1-4`) and appears nowhere under `src/server/` | PASS (fixed in 10:58 edit) | - |
| 27 | Friend coordinates never sent to Nominatim/OSRM/Overpass; only query/route endpoints (lines 171-173) | Policy comment `src/osm.rs:14`; the route UI sends only route endpoints (`web/app/nav.js:453`); no friend id or share data is sent | PASS (qualified) | The route endpoints themselves are coordinates. If a friend's pin can ever become an endpoint, the first clause is false. Keep the existing "only the query or the route endpoints" qualifier. |
| 28 | Transport/CSP: strict CSP, `frame-ancestors 'none'`, documented inline-style/wasm relaxations, HSTS absent, JSON API headers differ (lines 117-121, 175-179) | Live `/` sends `Content-Security-Policy: default-src 'self'; ... style-src 'self' 'unsafe-inline'; script-src 'self' 'wasm-unsafe-eval'; ... frame-ancestors 'none'`, `X-Frame-Options: DENY`, no HSTS. Live `/health` and `/map/catalog` return 200 without CSP/XFO, matching "JSON API responses currently do not carry the same header set" | PASS | - |

### 3. Test counts and live checks

| # | Claim (report line) | Evidence | Verdict | Correction |
|---|---|---|---|---|
| 29 | Library has 328 unit tests (line 220) | Built lib harness `target/debug/deps/pinpoint_desktop-43be06fe031c27d0.exe --list` reports exactly **328** tests; code is unchanged since `345aa37f` | PASS | - |
| 30 | 24 test binaries (line 220) | `cargo metadata`: 13 bins + 10 integration tests + 1 lib = 24 test-capable targets. Under `cargo test --locked`, `pinpoint-offline-index` is skipped (requires `offline-build`) and the doc-test target brings the executed sections to 24 (12 bins + 10 tests + lib + doc-tests) | PASS (composition note) | If challenged, spell out the composition: "24 test targets (13 bins + 10 integration + lib), one bin feature-gated." |
| 31 | `tests/location_consent.rs` 10 passed (line 225) | 10 `#[tokio::test]` functions in the file; names cover consent, precision, pause/revoke, expiry, invalid values, check-ins/emergencies | PASS | - |
| 32 | `tests/today.rs` 2 passed (line 226) | 2 tests: `trail_is_owner_only_and_records_each_publish`, `place_notes_are_owner_only_and_validated` | PASS | - |
| 33 | `tests/contract.rs` 11 passed (line 227) | 11 `#[tokio::test]` functions, including CSRF, numeric ids, and `today_endpoints_are_owner_paths_with_csrf_on_writes` | PASS | - |
| 34 | `tests/assets.rs` 11 passed (line 228) | 11 tests, including `today_and_notes_assets_are_wired`, CSP, no-third-party-host and service-worker no-API-cache checks | PASS | - |
| 35 | `tests/router_probe.rs` 17 passed (line 229) | 17 test functions, including health, session revoke, admin gates, diagnostics/audit, map routes, privacy | PASS | - |
| 36 | `tests/account_delete.rs` 1 passed (line 230) | 1 test | PASS | - |
| 37 | `tests/auth_password.rs` 1 passed (line 231) | 1 test | PASS | - |
| 38 | "Latest result: pass" for fmt/clippy/build/test (line 220) | CI run 44265766973 and the tag run 44265793804 both show `Format check`, `Clippy`, `Build (locked)` and `Tests (locked)` success on Linux and macOS at `345aa37f` | PASS | The four-command gate passes, but the `rust` job still fails at `cargo-audit`; see rows 48-49. |
| 39 | Latest live run on v2.6.1: 14/14 functional checks (lines 249-253) | No committed log or script. The bullet list at lines 237-247 enumerates 10 checks, not 14. No live-check script exists in `scripts/`; `scripts/v2/check.ps1` is an offline build gate. `tests/live_api.rs` is `#[ignore]`d and still targets a removed Go API | UNVERIFIED | Attach the run transcript, or change to "manual live check, transcript not archived" and reconcile 14 with the 10 listed checks. |
| 40 | Earlier v2.5.2 run passed 24/24 (line 253) | No artifact anywhere in the repo; only the report/handout repeat the number | UNVERIFIED | Attach the v2.5.2 log, or drop the 24/24 claim. |
| 41 | Live web UI 9/9 (lines 257-259) | No run log. The parenthetical lists 7 checks (empty-map prompt, online map, two-point trail, trail toggle, photo preview, note save/marker, mobile overflow), not 9 | UNVERIFIED | Attach the browser-run transcript, or label the checks manual and reconcile 9 with the 7 listed. |
| 42 | Offline web 7/7 (lines 260-261) | No run log. The parenthetical lists 4 checks (install, reload, map, search), not 7 | UNVERIFIED | Attach the offline-run transcript, or reconcile 7 with the 4 listed. |
| 43 | Sharing UI unit checks 17/17 (line 262) | `node web/app/test/sharing-ui.mjs` prints `sharing UI checks passed: 17` and exits 0 | PASS | - |
| 44 | Unauthenticated check-ins/emergencies return 401 (line 246) | Live `GET /api/v1/locations/check-ins` -> 401, `/emergency` -> 401, `/history` -> 401 | PASS | - |
| 45 | Online search/routing works on the live system (lines 235-248, 286) | Live `/map/search?q=Chisinau&limit=1` -> 200 with a Chișinău result; live `/map/route?...mode=driving` -> 200, 138.1 km, 7621 s, via Tiraspol-Bălți/M5 | PASS | - |

### 4. Data, CI, docs and endpoints

| # | Claim (report line) | Evidence | Verdict | Correction |
|---|---|---|---|---|
| 46 | Migration 16 adds `pinpoint_location_history` and `pinpoint_place_notes` (line 183) | `src/server/migrations.rs:133-140` | PASS | - |
| 47 | Direct writes protect users/sessions/friendships/shares/location/trail/notes; snapshot no longer overwrites (lines 201-205) | `persist()` writes the JSONB snapshot plus normalized tables `src/server/state/mod.rs:245-305`; `init_postgres`/`refresh_from_db` call `load_normalized` first and only fall back to the snapshot `src/server/state/mod.rs:192-241`; history/notes are `#[serde(skip)]` `src/server/state/store.rs:37-44` | PASS | - |
| 48 | "CI: Rust, wasm, map QA and offline data checks pass" (lines 271-272) | CI run **44265766973** (main, `345aa37f`) and tag run **44265793804** (`v2.6.1`) both conclude **failure**. Jobs: `wasm` success, `client-macos` success, `release-windows` success; `rust` fails at step **Dependency vulnerability audit (cargo-audit)** after fmt/clippy/build/tests succeed | WRONG | Replace with: "CI is red on v2.6.1. `wasm`, `client-macos`, `release-windows`, Map QA and Offline data pass; the `rust` job passes fmt/clippy/build/`cargo test --locked` but fails `Dependency vulnerability audit (cargo-audit)` (runs 44265766973 and 44265793804)." |
| 49 | "The macOS job has an unrelated flaky `offline_install` test" (lines 271-272, 333-335) | Both v2.6.1 CI runs show `client-macos` **success**; the only red job is `rust` at `cargo-audit`. No macOS `offline_install` failure appears in these runs | WRONG | Replace with: "**CI red at the dependency audit.** The v2.6.1 macOS job passes; the `rust` job fails `cargo-audit`. Resolve or pin the advisory before claiming a green CI." |
| 50 | Offline data checks pass (line 271) | Workflow `Offline data` succeeded on PR run `3ddb1a10`; it is path-filtered and did not run on `345aa37f` | PASS (qualified) | Say "Offline data passed on the PR; it is not part of the v2.6.1 commit run." |
| 51 | Release `v2.6.1` artifact published (lines 9, 266) | GitHub Release workflow conclusion success for `v2.6.1`; release is latest, not draft/prerelease | PASS | - |
| 52 | Presentation is a 13-slide deck (line 279) | `docs/midterm2/Presentation.md` has `## Slide 1` through `## Slide 13`; `deck-qa.md:5,12` confirms 13/13 render and 13 PDF pages | PASS | - |
| 53 | 8-minute run (line 286) | `Demo-Script.md:3` says "6-8 minutes" and `:40` says "6-8 min" | PASS | - |
| 54 | Screenshot set exists (line 283) | `docs/midterm2/assets/01-login.png` ... `08-route.png` all exist; `deck-qa.md:114-117` confirms the 6 referenced images load | PASS | - |
| 55 | Demo uses real accounts, not seeded rows (lines 289-290) | No seeded users/pins in migrations or `Store::new`; registration is the public route `src/server/auth_handlers.rs:174+` | PASS (qualified) | Add "demo accounts" rather than "every account"; admin `POST /api/v1/users/` also exists (row 21). |
| 56 | Appendix A endpoint list (lines 359-373) | All listed paths exist: auth `src/server/mod.rs:254-281`, friendships/users `src/server/mod.rs:332-365`, locations `src/server/mod.rs:366-412`, diagnostics/admin `src/server/mod.rs:303-330`, diagnostics report `src/server/mod.rs:324-329` | PASS | - |
| 57 | Appendix B health JSON (lines 388-389) | Live body matches exactly (see row 2) | PASS | - |

---

### 5. Blocking corrections, copy-paste ready

1. **Abstract, lines 21-22.** Replace:
   > The project is implemented as one Rust codebase with three client surfaces: a web client, a desktop client (eframe/egui), and an Android build of the same client.

   with:
   > The project is one repository: a Rust/Axum API and a Rust native client (eframe/egui, also built for Android), plus a vanilla-JavaScript/MapLibre/PMTiles web client served by the same Rust server. The Rust `pinpoint-web*` binaries are native stubs for the wasm compile check, not the shipped web UI.

2. **Offline row, line 82.** Replace:
   > Moldova pack (139 MB transfer, 204 MB installed), OPFS install, service-worker range serving, offline search; Romania pack in the catalog

   with:
   > Moldova native pack: 138.5 MB transfer / 204.0 MB installed; web OPFS pack: 220.3 MB (93.2 MB PMTiles + 6.8 MB search SQLite + 120.3 MB Valhalla tar); OPFS install, service-worker range serving, offline search. Romania data is published from `pinpoint-maps` but is not yet in either client catalog.

3. **CI, lines 271-272 and 333-335.** Replace:
   > CI: Rust, wasm, map QA and offline data checks pass. The macOS job has an unrelated flaky `offline_install` test; it is not part of the demo path.

   with:
   > CI is red on v2.6.1. `wasm`, `client-macos`, `release-windows`, Map QA and Offline data pass; the `rust` job passes fmt/clippy/build/`cargo test --locked` but fails `Dependency vulnerability audit (cargo-audit)` (runs 44265766973 and 44265793804). There is no macOS `offline_install` failure in these runs.

   Replace the limitation at lines 333-335 with:
   > **CI red at the dependency audit.** The v2.6.1 `rust` job fails `cargo-audit`; fmt/clippy/build/tests and the `client-macos` job pass. Resolve or pin the advisory before claiming a green CI.

4. **Live run, lines 249-253.** Either attach the transcript, or replace with:
   > The two-account live check is a manual run; no transcript is archived. `scripts/v2/check.ps1` is an offline build gate that never contacts the live service, and `tests/live_api.rs` is `#[ignore]`d and still targets a removed Go API.

   The 14/14, 24/24 and "expected 2.6.0 version string" details are not reproducible from the repository: the report's own 14/14 bullet list has 10 items, and no committed script expects `2.6.0`.

5. **Browser checks, lines 257-262.** Either attach the runs, or change to:
   > Manual checks (transcript not archived): 9/9 live UI, 7/7 offline. The sharing UI check is reproducible: `node web/app/test/sharing-ui.mjs` prints `sharing UI checks passed: 17`.

   The 9/9 parenthetical lists 7 checks and the 7/7 parenthetical lists 4 checks.

6. **Screenshot footer, lines 394-395.** Replace:
   > All screenshots are from the deployed v2.6.0/v2.6.1 system; the native screenshot is the v2.6.0 theme build.

   with:
   > Screenshots are from the demo environment; the PNGs carry no embedded version. The native screenshot is the v2.6.0 theme build.

### 6. Minor precision fixes (not blocking)

- **Line 76:** "emails are not searchable" -> "emails are not searchable by other residents" (admin search matches email).
- **Line 35:** "every account is registered through the public flow" -> "no seeded accounts; demo accounts are registered through the public flow" (admin create path exists).
- **Line 79 / 195:** "7-day server retention" -> "pruned to 7 days on each publish" (no scheduled purge).
- **Line 80:** "bounded to 675 KB" -> "server-enforced at about 675 KB decoded; the browser downsizes but does not verify the encoded size".
- **Lines 268-269:** "release key (SHA-256 ...)" -> "release certificate (SHA-256 ...)"; the public key digest is different (`artifact.md:124-128`).
- **Line 101 (architecture diagram):** the API box says "session + CSRF + rate limits"; §4 correctly says there is no per-IP server-side rate limit and only account lockout. Change to "session + CSRF + account lockout" or "client-side rate limits".
- **Line 117:** "security-header middleware" is loose wording: headers are applied by `web_handlers::secure()` in each HTML/static handler, not a router layer. The following sentence about JSON API responses is confirmed live.

### 7. What remains unverified

- 14/14 on v2.6.1 and 24/24 on v2.5.2: no log, script or captured output in the repo.
- 9/9 live web UI and 7/7 offline: no browser-run transcript; the checked-in harnesses are automated/mocked, not live-run logs.
- The "expected 2.6.0" failure detail: no committed script expects 2.6.0; the server and all repo version strings are 2.6.1.
- Screenshot provenance (v2.6.0/v2.6.1).
- Physical-device install/launch of the APK (the APK itself is verified by `artifact.md`).

### 8. Other repository observations

- `tests/live_api.rs` is an ignored legacy test whose header still says "real Go API" and uses seeded `alice@example.com` accounts. The Go backend is gone and the live system has no seeds, so this file cannot be used as live-run evidence and is stale documentation.
- `scripts/v2/check.ps1` is a local/offline gate (Rust + offline pipeline + Node assets). It does not contact `https://pinpoint-uj4y.onrender.com`; there is no committed live-check script.
- The live `/map/catalog` and both client catalogs list only Moldova (plus the Monaco fixture); Romania exists only as a `pinpoint-maps` data release.
- The 10:58 report edit fixed the cookie/rate/middleware text; the remaining code-versus-report gaps are the offline catalog, the CI status and the unarchived live/browser runs.

### 9. Method limits

- No accounts were registered and no authenticated live write was attempted (per instructions), so registration/login, friend accept, share visibility, pause/resume/revoke and account deletion were checked against code/tests, not against the live service.
- The full `cargo test --locked` was not re-run. CI records the four gate steps as passing at `345aa37f`; the already-built lib harness lists 328 tests, and the checked-in test source supplies the suite counts.
- APK manifest/signature evidence is from the pre-existing review `docs/midterm2/reviews/artifact.md` and the GitHub asset metadata, not from a fresh APK download.
- GitHub Actions job logs require authentication (the log endpoint returned 403); job/step conclusions were read from the public API.
---

## report-security-factcheck (originally reviews/report-security-factcheck.md)

## Security and privacy fact-check - Midterm 2 report

**Checked:** 2026-11-18, branch `docs/midterm2` (HEAD `5285bc6b`).
**Report version checked:** the current working-tree
`docs/midterm2/Midterm2-Report.md` (326 lines; `git diff --stat` shows 25
insertions / 14 deletions against HEAD). The file changed while this review was
in progress, so this review checks the current version, not the HEAD version.
Earlier wording that claimed `Secure` cookies or rate-limited registration has
already been corrected or caveated in the current text.
**Method:** static review only. No existing file was edited, no code changed,
no test was re-run, and no live endpoint was queried.
**Verdict: mostly accurate, not fully clean.** The consent/authorization core is
accurate and is backed by real tests. Two claims are still **wrong** and nine are
**overstated**; most of the overstatements are wording. The report already
discloses the main gaps (no `Secure`, no HSTS, no per-IP limit, no API security
headers) in section 9. Fix the absolute-expiry row and the OSM sentence before
submission.

### Claims that now hold (credit where due)

These were wrong or overstated in the earlier draft and are now consistent with
the code:

- The report says the session cookie is `HttpOnly; SameSite=Lax` but **not**
  `Secure`, has no `__Host-` prefix and no HSTS (report l.165-167, l.327-330).
  That matches `src/server/auth_handlers.rs:28-35`; there is no `Secure` flag in
  the app and no HSTS in the Rust server.
- The report says there is **no per-IP server-side rate limit**, only a login
  lock after five failures (report l.167, l.331-332). That matches
  `src/server/auth_handlers.rs:95-136` and the absence of any rate-limit layer
  in `src/server/mod.rs:148-248`; `src/security/rate_limit.rs` is used by the
  desktop client, not the API.
- The report documents the CSP relaxations: inline styles for MapLibre and
  `wasm-unsafe-eval` for SQLite (report l.178-179). That matches
  `src/server/web_handlers.rs:74-79`.
- The report says JSON API responses do not carry the HTML security-header set
  (report l.119, l.308, l.327-330). That is accurate: `secure()` is applied by
  the web/status handlers, not to JSON API responses.

---

### 1. Authentication and sessions

| Claim (report) | Evidence | Verdict |
|---|---|---|
| Argon2id password hashes (report l.161) | `src/security/password.rs:24-35` uses `Argon2::default()`; the crate default is Argon2id v19, m=19456 KiB, t=2, p=1 (`argon2` 0.6.0 `src/params.rs:48-67`; `Cargo.lock:252-253`). `password.rs:107-114` asserts the `$argon2id$` prefix and round-trip. | **PASS** |
| Opaque 256-bit server-side sessions (report l.161) | `src/server/state/sessions.rs:24-35`: 32 random bytes (256 bits), stored as a SHA-256 hash, not the cookie value. `sessions.rs:253-256` pins the hash-not-raw-id property. | **PASS** |
| `HttpOnly` + `SameSite=Lax` cookies (report l.162) | `src/server/auth_handlers.rs:28-31`: `session_id=...; Path=/; HttpOnly; SameSite=Lax`. Clearing uses the same flags plus `Max-Age=0` (`auth_handlers.rs:33-35`). | **PASS** |
| No `Secure`, no `__Host-`, no HSTS (report l.165-167, l.327-330) | Both cookie builders omit `Secure` (`auth_handlers.rs:28-35`); no `Strict-Transport-Security` is emitted by the Rust server; the HTTPS compose profile adds HSTS at nginx (`docker/nginx-gateway-https.conf:17`), but the live `pinpoint-server` does not terminate TLS itself. | **PASS** (accurate disclosure) |
| Session table: "Idle/absolute expiry" (report l.191) | `src/server/state/sessions.rs:40-47` is a sliding idle TTL (default 720 min); `sessions.rs:61-63` tests only `last_activity`. `pinpoint_sessions` stores `created_at` but it is never checked (`src/server/migrations.rs:112`). No absolute lifetime exists. | **WRONG** |
| CSRF token bound to the session, required in `X-CSRF-Token` on unsafe methods (report l.162-163) | `src/server/mod.rs:84-112` loads the session, rejects non-GET/HEAD/OPTIONS without an exact token, and injects the session user. The web client sends the header on non-GET (`web/app/app.js:39`); `tests/router_probe.rs:214-242` and `tests/contract.rs:88-112` pin it. | **PASS** |
| Login locks an account after five failures (report l.164, l.331) | `src/server/auth_handlers.rs:95-136`: five failed attempts set `locked_until` to now + 15 minutes; a locked account gets HTTP 429. | **PASS** |
| No per-IP server-side rate limit (report l.167, l.331-332) | No rate-limit middleware or per-IP limiter exists in `src/server/mod.rs:148-248` or `src/bin/auth.rs:25-33`; registration has no limiter (`auth_handlers.rs:174-268`). The only inbound throttles are the login lockout and a 2-permit routing semaphore (`src/server/mod.rs:1053-1063`). | **PASS** (accurate disclosure) |
| "Sessions are revocable; sign out everywhere and password changes invalidate them" (report l.163-164) | Single-process path is correct: logout/logout-all delete local and DB rows (`auth_handlers.rs:271-286,564-580`), password change revokes all sessions (`auth_handlers.rs:479-488`), and `delete_user_sessions` removes both copies (`sessions.rs:199-210`). But `get_session` returns a locally cached session without re-reading Postgres (`sessions.rs:107-116`), and `converge` refreshes users/friendships/shares/locations, not sessions (`state/mod.rs:218-243`). On a second replica that already cached the session, a logout-all/password change on replica A does not invalidate it until its idle timeout. | **OVERSTATED** |
| Architecture diagram: "session + CSRF + rate limits" (report l.101) | No per-IP/per-user rate-limit middleware exists. The label is broader than the implementation; the body and section 9 are more precise. | **OVERSTATED** |

---

### 2. Consent, precision, expiry and ownership

| Claim (report) | Evidence | Verdict |
|---|---|---|
| Directional share; friendship is not consent; `from_friend` rows hidden from "Who can see me" (report l.143-145) | `src/server/locations_handlers.rs:19-38` requires an accepted friendship **and** an active, unexpired share owned by the location owner, and excludes `direction == "from_friend"`. `list_shares` filters the owner's view at `locations_handlers.rs:170-175`. `tests/location_consent.rs:78-190` proves an accepted friendship alone returns nothing; `:589-627` proves `from_friend` is not a grant. | **PASS** |
| Exact/approximate/city-only; 0.01 and 0.1 degree; applied on read; unknown precision rejected rather than exact (report l.147-149) | `locations_handlers.rs:40-49` (0.01 = 2 dp, 0.1 = 1 dp); create/update validate the three values (`:77-88`, `:207-215`); `GET /locations/friends` applies the share's precision on read (`:596-607`). Unknown stored values degrade to `city_only`, never `exact` (`:45-48`), and are excluded by `visible_share` (`:31`). `tests/location_consent.rs:629-677` pins exact coordinates. | **PASS** |
| Expiry checked on every read; a paused share is inactive (report l.151-153) | `visible_share` checks `is_active` and parses `expires_at` fail-closed (`locations_handlers.rs:25-37`); `share_json` reports `is_active && !is_expired` (`src/server/handlers.rs:59-71`). `tests/location_consent.rs:408-467` covers expired shares and resume attempts. | **PASS** |
| UI preserves the original expiry when pausing and never rewrites precision on a pause (report l.152-153) | `web/app/sharing.js:71-90`: pause returns only `{ is_active: false }`; resume copies `current.expires_at` and the form precision. | **PASS** |
| Only the owner can pause, resume, edit or delete a share; missing/foreign share returns the same not-found envelope (report l.155-156) | PATCH and DELETE locate by id and require `owner_id == cu.user_id`, otherwise return `SHARE_NOT_FOUND` (`locations_handlers.rs:190-195`, `:284-293`). `tests/location_consent.rs:286-358` and `:470-536` cover foreign delete/PATCH. The envelope is the generic `error_envelope`, which is HTTP **400**, not 404 (`src/server/mod.rs:1170-1177`). | **PASS** (note the 400 status) |
| Check-ins and emergency alerts require authentication and are owner-scoped; another user cannot list or delete them (report l.158-159) | `require_current_user` returns 401 (`src/server/handlers.rs:13-26`); check-in list/delete filter/guard on `user_id` (`locations_handlers.rs:700-750`); emergency list/resolve are owner-scoped (`:820-875`). `tests/location_consent.rs:679-780` covers 401 and cross-user 400. There is no emergency delete endpoint; resolve is the owner-only mutation. | **PASS** |
| Account deletion revokes the session and login (report l.247, l.306) | `purge_user` removes the user and the relationship/location rows (friendships, shares, locations, check-ins, emergencies, history, notes) (`src/server/users_handlers.rs:305-327`); `sql_delete_user` also deletes reports, audit rows, sessions and the rollback snapshot (`src/server/state/users.rs:261-321`). `tests/account_delete.rs:36-149` covers confirmation, password proof, session invalidation and login failure. Same-process claim is correct; the cross-replica cache caveat is in row 9 above. | **PASS** (single-process) |
| "The server enforces every access decision; the client is never trusted" (report l.61-62) | Handlers use `cu.user_id`, never a body-supplied user id; ownership checks are server-side (`locations_handlers.rs`, `users_handlers.rs`). The multi-replica session cache is a server-side gap, not a client-trust gap. | **PASS** |

---

### 3. Data, privacy and retention

| Claim (report) | Evidence | Verdict |
|---|---|---|
| Latest location + bounded history + private notes; no continuous background tracking (report l.169-171) | `publish_location` replaces one `pinpoint_locations` row and appends to history (`locations_handlers.rs:300-358`); history is only written on an explicit publish (`src/server/state/locations.rs:232-277`); notes are explicit creates (`locations_handlers.rs:421-493`). No background tracker exists. | **PASS** |
| "7 days; 24 hours returned" and "7-day server retention" (report l.79, l.195) | `GET /locations/history` returns a 24 h window (`locations_handlers.rs:370-373`). Old rows are deleted only when the same user publishes again (`state/locations.rs:269-276`); there is no scheduled sweep, and the in-memory path has no pruning at all (`:253-255`). A user who stops publishing keeps older rows. | **OVERSTATED** |
| Private notes are owner-only and bounded to 675 KB (report l.80) | Create/list/delete filter on `user_id` (`locations_handlers.rs:495-576`); `tests/today.rs:121-226` covers owner-only list/delete and validation. The server cap is 900,000 base64 characters (`MAX_PHOTO_CHARS`, `locations_handlers.rs:410-418`), which is about 675 KB decoded; the browser downscales to at most 1024 px before encoding (`web/app/app.js:498-513`). | **PASS** |
| "Friend coordinates are never sent to Nominatim/OSRM/Overpass; those calls receive only the query or the route endpoints" (report l.171-173) | Search sends the query plus a fixed Moldova viewbox (`src/osm.rs:323-360`); reverse sends the tapped point (`:364-370`); route sends the two endpoints (`:377-454`). The native "Navigate to friend" action sets the friend's received coordinates as the route destination (`src/ui/map.rs:360-404`) and the route sheet sends those endpoints (`src/ui/route.rs:752-770`). Those coordinates therefore reach OSRM (and the server's `/map/route` proxy) when the user explicitly routes to a friend. No friend coordinates are sent by share reads, search or background refresh. | **WRONG** |
| Direct writes for "users, sessions, friendships, shares, the latest location, the trail and notes"; a whole-store snapshot no longer overwrites these tables (report l.201-205) | Sessions, friendships, shares, locations, trail and notes are direct-write-only: `sessions.rs`, `friendships.rs:41-49`, `state/locations.rs:148-176`, `record_location` `:232-277`, `sql_insert_note` `:281-300`. **Users are not**: `persist_users` upserts every user row from the in-memory snapshot, including `password_hash`, `totp_secret`, `mfa_*`, `failed_login_attempts` and `locked_until` (`src/server/state/users.rs:88-119`). A stale replica can therefore overwrite a concurrent password/MFA/lockout change, although the per-request/per-5 s refresh narrows the window. | **OVERSTATED** |
| "Append-only admin audit" (report l.84, l.199) | The admin API has only `GET /admin/audit`; there is no update/delete route (`src/server/mod.rs:305-322`, `src/server/diagnostic_handlers.rs`). But account erasure explicitly deletes rows where the erased user was the actor (`state/users.rs:278`) or anonymises them when DELETE is denied (`:300-302`). "Append-only" is true through the API, not for erasure. | **OVERSTATED** |
| "User-initiated PII-free reports" (report l.198) | `diagnostic_handlers.rs:114-123` attaches the reporter's numeric id and public handle when signed in; the report row stores `user_id` and `username` (`src/server/state/diagnostics.rs`). No email, IP, coordinates or device id is stored, so it is pseudonymous, but not literally PII-free. | **OVERSTATED** |
| No demo accounts and no seeded pins; every account registered through the public flow (report l.289-290) | `Store::new` starts empty (`src/server/state/store.rs:65-79`); no seed path exists in `src/bin`; `demo_client` is a client, not a server-side seed (`src/bin/demo_client.rs:8`). An admin can create users through `POST /users/`, but no demo rows ship. | **PASS** |
| No real user data in tests (report l.65-66) | Tests use `.invalid` addresses and fictional names, e.g. `tests/location_consent.rs:83-85` and `tests/today.rs:82-83`. | **PASS** |

---

### 4. Browser, transport and headers

| Claim (report) | Evidence | Verdict |
|---|---|---|
| "HTML and static responses pass through the security-header middleware, session validation and CSP" (report l.117-119) | There is no security-header middleware. `session_auth` and `converge` are the only global layers (`src/server/mod.rs:148-248`); `secure()` is called per response by `web_handlers` (`src/server/web_handlers.rs:83-117`) and the status handlers (`src/server/status.rs:39,48`). The substantive claim (HTML/assets get the headers; JSON API does not) is correct, but the word "middleware" is not. | **OVERSTATED** |
| "JSON API responses currently do not carry the same header set" (report l.119, l.308, l.327-330) | API handlers return JSON without `secure()`; only web/status handlers apply CSP/XFO/nosniff. In compose, nginx adds a narrower CSP and XFO to API routes (`docker/nginx-gateway.conf:24-26`), but not the web CSP. | **PASS** (accurate disclosure) |
| Strict CSP, `frame-ancestors 'none'`, no third-party scripts and no trackers (report l.176-179) | `src/server/web_handlers.rs:74-79` sets `default-src 'self'`, `script-src 'self' 'wasm-unsafe-eval'`, `style-src 'self' 'unsafe-inline'`, `font-src 'self'`, `frame-ancestors 'none'`, `object-src 'none'`. `tests/assets.rs:178-247` pins the header, the single remote host and COEP/COOP/CORP. `tests/assets.rs:40-176` bans third-party asset hosts. "Strict" is relative (`unsafe-inline` styles), but the claimed properties hold and the report documents the relaxations. | **PASS** |
| "The web client is same-origin" (report l.176) | The CSP allows `https://tiles.openfreemap.org` in `img-src` and `connect-src` (`web_handlers.rs:74-79`), and the opt-in online basemap loads that host's style/tiles (`web/app/index.html:10`, `web/app/map.js:3,627`). App assets, API and OSM proxies are same-origin; the blanket phrase is not. | **OVERSTATED** |
| No trackers, no third-party scripts, no IP geolocation (report l.65-66) | `tests/assets.rs` bans analytics/CDN hosts and remote subresources; `web/app/app.js` has no remote fetches. No IP parsing/logging exists in `src` (no `ConnectInfo`/`remote_addr`/`X-Forwarded-For` use), and `loggable_uri` strips query strings (`src/server/mod.rs:116-119`). Note: the native client's once-a-day GitHub releases check is an automatic third-party request, disclosed in `docs/PRIVACY.md:24-29`; it is not analytics or a tracker. | **PASS** (with that note) |
| "HTTPS off loopback; plain HTTP is only accepted for loopback development" (report l.175-176) | `src/api.rs:24-76` accepts `https`, loopback `http`, and plain HTTP to hosts explicitly listed in `PINPOINT_ALLOW_PLAINTEXT_HOSTS` (internal container deployments). The Rust server does not redirect HTTP to HTTPS or emit HSTS; the HTTPS compose profile adds a 301 and HSTS at nginx (`docker/nginx-gateway-https.conf:4-17`), and the live platform proxy is outside this repo. | **OVERSTATED** |
| "HSTS is not sent" (report l.179, l.328) | No HSTS header is emitted by the Rust server. The HTTPS compose profile adds it at nginx, but that is not the live `pinpoint-server` path. The platform proxy could add it; not checked here. | **PASS** (accurate for the app) |

---

### 5. Test evidence (static counts only)

The suite counts in section 6.1 are correct as **function counts**:

| Suite | Report | Static count | Note |
|---|---|---|---|
| `tests/location_consent.rs` | 10 | 10 | matches |
| `tests/today.rs` | 2 | 2 | matches |
| `tests/contract.rs` | 11 | 11 | matches |
| `tests/assets.rs` | 11 | 11 | matches |
| `tests/router_probe.rs` | 17 | 17 | matches |
| `tests/account_delete.rs` | 1 | 1 | matches |
| `tests/auth_password.rs` | 1 | 1 | matches |

"24 test binaries" also checks out structurally: 13 `[[bin]]` targets in
`Cargo.toml`, plus the library test harness and 10 integration-test files =
24. The claim "328 unit tests" was **not** reproduced: a static count of
`#[test]`/`#[tokio::test]` attributes across all `cfg(target_os)` branches is
348, so 328 is plausible for one OS but is not proven here. No test was executed
for this review, so "10 passed" etc. are counts, not independently confirmed
results.

---

### 6. Exact corrections for the report

1. **Absolute expiry (l.191).** Replace "Idle/absolute expiry" with "Sliding
   idle expiry (12 h default, `PINPOINT_SESSION_IDLE_MINUTES`); no absolute
   lifetime". Code fix if an absolute cap is intended: enforce `created_at +
   max_lifetime` in `StoredSession::is_expired`.

2. **Friend coordinates and OSM (l.171-173).** Replace with: "Search sends only
   the query (plus a fixed Moldova viewbox); routing sends the two endpoints. A
   user-initiated 'Navigate to friend' uses the friend's received coordinates as
   the route destination, so those coordinates do reach OSRM; no friend
   coordinates are sent by share reads, search or background refresh."

3. **Users are not direct-write-only (l.201-205).** Replace "Direct writes are
   used for ... users ... A whole-store snapshot no longer overwrites these
   tables" with: "Direct writes are used for sessions, friendships, shares, the
   latest location, the trail and notes. `pinpoint_users` is still upserted from
   the in-memory snapshot in `persist_users`, including password/MFA/lockout
   fields, so it is not covered by the no-snapshot guarantee."

4. **Seven-day retention (l.79, l.195).** Replace "7 days; 24 hours returned"
   and "7-day server retention" with: "24 h returned; rows older than 7 days are
   pruned on the next publish (no scheduled sweep; the in-memory store does not
   prune)."

5. **Append-only audit (l.84, l.199).** Replace with: "Append-only through the
   admin API; account erasure deletes or anonymises rows where the erased user
   was the actor."

6. **PII-free diagnostics (l.198).** Replace with: "User-initiated pseudonymous
   reports: category, message, app version/platform, plus the reporter's numeric
   id and public handle when signed in; no email, IP, coordinates or device id."

7. **"Security-header middleware" (l.117-119).** Replace with: "HTML and static
   responses are served by the web handlers, which apply the security headers
   and CSP with `secure()`; all requests also pass through `session_auth`.
   JSON API responses currently do not carry the same header set." The rest of
   the paragraph is accurate.

8. **Diagram "rate limits" (l.101).** Change "session + CSRF + rate limits" to
   "session + CSRF + login lockout", or add the limiter. The body and section 9
   already say there is no per-IP limit.

9. **"The web client is same-origin" (l.176).** Replace with: "The app assets,
   API and OSM proxies are same-origin. The CSP allows
   `https://tiles.openfreemap.org` for the opt-in online basemap; no
   third-party scripts or trackers are loaded."

10. **Transport (l.175-176).** Replace "plain HTTP is only accepted for loopback
    development" with: "plain HTTP is accepted for loopback and for hosts
    explicitly listed in `PINPOINT_ALLOW_PLAINTEXT_HOSTS` (internal
    deployments); production relies on the TLS terminator. The Rust server does
    not redirect HTTP to HTTPS or set HSTS; the HTTPS compose profile does."

11. **Session revocation (l.163-164).** Scope the sentence to the single-process
    demo, or fix the code: "In the single-process demo, logout, logout-all and
    password changes revoke sessions immediately. Across replicas, a session
    cached by another replica can survive until its idle timeout because
    `get_session` short-circuits on the local cache and `converge` does not
    refresh sessions."

12. **Not-found status (l.156, precision only).** Say "the same
    `SHARE_NOT_FOUND` envelope (HTTP 400, not 404)" so a reader does not expect
    a 404.

13. **Precision read fallback (l.149, precision only).** Add: "On read, an
    unrecognised stored level degrades to `city_only`, never `exact`." The
    create/update path does reject unknown values, as written.

---

### 7. Additional implementation risk (not a report claim, but security-relevant)

`trigger_emergency` updates the in-memory latest location and sets every share
owned by the user to `is_active = true` (`src/server/locations_handlers.rs:775-817`),
but it does **not** call `sql_upsert_location` or `sql_upsert_share`.
`persist_locations_domain` deliberately does not write shares or locations
(`src/server/state/locations.rs:153-158`), so the next `refresh_from_db`
(per-request `converge` or the 5 s background loop) reloads the old location and
the old share flags. The emergency alert row itself does persist (it is upserted
by `persist_locations_domain`). Consequences: an emergency activation is
transient on Postgres, and an emergency cannot durably override a pause. If the
report presents emergency activation as durable, add this caveat or fix the
handler to write both rows directly.

---

### 8. Not verified here

These are evidence claims in sections 6.2-6.4 that cannot be checked from the
repository; they are not marked PASS.

- The 14/14 live API run and the earlier 24/24 demo-hardening run (l.249-253).
  No committed script output or log was found.
- The 9/9 browser, 7/7 offline and 17/17 sharing-UI checks (l.257-262).
- CI status, including the macOS `offline_install` flake (l.271-272).
- Live `/health` version `2.6.1` and PostgreSQL connectivity (l.270).
- The APK size, manifest, ABIs and signing certificate (l.266-269). These are
  covered separately by `docs/midterm2/reviews/artifact.md`, which found them
  correct.
- The 328-unit-test total and the "latest result: pass" claim (l.220). No test
  run was performed for this review.

---

*Static review of the current `docs/midterm2/Midterm2-Report.md` against the
tree. No existing file was modified; this review is the only file added.*
---

## wiki-alignment (originally reviews/wiki-alignment.md)

## Wiki alignment review - Midterm 2

**Checked:** 18 November 2026, branch `docs/midterm2`, package v2.6.1.
**Baseline:** local wiki clone `pinpoint-wiki` (four Task 1 pages plus the SDLC
pages they link; wiki source pinned at commit `2f39d4f`).
**Verdict:** the Midterm 2 package is stronger than the prior Task 1 package on
delivered evidence and live deployment, but it drops three structural elements
the prior assessment used: an architecture segment, a live security segment and
requirement-ID traceability. The wiki also still describes the 4 November Rust
scaffold and the FastAPI/Python MVP, so it now contradicts the report. None of
this blocks the submission; the P0 items below are the ones to fix before the
defence.

**Scope:** the four named Task 1 pages plus the SDLC pages they link; this is
not a full wiki audit. No wiki file was edited, and the wiki snapshot is pinned
at `2f39d4f`, so recheck the P0 rows if the wiki has moved.

### 1. Prior structure vs Midterm 2

| Prior element | Where it lived | Midterm 2 status | Gap |
|---|---|---|---|
| Dated progress since the last milestone | Task 1 November, "Progress since September" | Missing | Report starts at v2.6.1; no table showing September MVP -> Rust transition -> v2.6.1 |
| Product at a glance with current limitations | Task 1 November, "Product and system at a glance" | Partial | Scope table omits freshness and check-ins/emergencies; statuses are not consistently Live/Partial/Deferred |
| Security risks with priority and action | Task 1 November, "Security risks and priorities" | Partial | Section 9 is a bullet list without impact, closure action or horizon |
| Plan with windows and exit evidence | Task 1 November, "Plan for the coming months" | Partial | Section 10 has 8 undated next steps; no exit evidence per item |
| Gates before the production path | Task 1 November, gates section | Missing | Only the Q&A answer says "not production-ready" |
| References to ADRs / SDLC / tests | Task 1 November, References | Missing | Report links only live app, source and release |
| Requirement -> business goal -> design -> implementation -> evidence | SDLC-15 matrix | Degraded | Report section 8 uses prose requirements, no FR IDs, no BG column, no status, no deferred list |
| Architecture demonstration | MVP Demo Script section 1 | Missing | Demo starts on the map; no architecture beat |
| Live security demonstration | MVP Demo Script section 3 | Missing | No negative checks, no cookie/CSP/audit walkthrough, no test evidence |
| Sessions and check-ins in the run of show | MVP Demo Script section 2 | Missing | Report claims them; demo shows neither |
| Evidence walkthrough | MVP Demo Script section 3 | Partial | Demo closes on `/health`; no test/CI/release page |
| Limitations and next steps close | MVP Demo Script section 4 | Partial | "What not to claim" exists; no plan close |
| Continuous speech with word counts | MVP Presentation Speech | Partial | Presentation.md has per-slide notes, not a word-counted transcript |
| Recorded demo fallback | MVP Presentation Speech | Missing | Screenshots are the fallback; no video. Optional unless an async submission is required |
| Realistic timing | MVP Demo Script, 15 minutes | Fixed | Header says ~8 minutes; current per-slide timings sum to 7:55 including the 110 s demo. Recheck after any slide edit |

### 2. Exact additions

#### 2.1 `Midterm2-Report.md`

1. **Header.** Replace `[Your name]` with the author. Add the submission date
   next to the version (the date is already there; keep it).
2. **Section 2, progress table.** Add a five-row table: 29-30 September MVP;
   October Rust transition; 13-14 November navigation/native work; 18 November
   v2.6.1 release; next milestone. Use release tags/PRs as evidence, not
   adjectives.
3. **Section 2, scope table.** Add two rows and make the status column honest:
   - `Safety`: check-ins and emergency alerts, owner-scoped; API plus the
     native "Trips & check-ins" screen; the main web app has no check-in tab (the `web/webk` kiosk is a prototype, not part of this demo).
   - `Freshness`: native map badge (`live`/`fresh`/`stale`/`dead`, from
     `src/models.rs::freshness_state`); the web friend-locations list shows
     `recorded_at` as local time but no badge.
   Mark partial items as `Partial`, not `Live`: web freshness badge, native
   photos, offline web routing, MFA enrolment, admin bootstrap, background
   tracking.
4. **Section 2 or 3, decisions.** Add a short table of scope decisions with
   ADRs: ADR-0006 (transport/session), ADR-0007 (Rust multiplatform),
   ADR-0012 (opaque sessions), ADR-0019 (account deletion), ADR-0020/0021
   (offline maps/catalog). One line each, matching the prior "scope decisions
   and why" element.
5. **Section 6.1.** Add the gate date and the `cargo test` summary line (for
   example "328 passed; 0 failed") or a CI run URL. "Latest result: pass" is not
   reproducible evidence.
6. **Section 6.2.** Resolve the 14/14 contradiction. Either fix the harness's
   expected version (`2.6.0` -> `2.6.1`) and rerun for a clean 14/14, or write:
   "14 functional checks passed; one harness assertion failed because it still
   expected 2.6.0 while `/health` correctly returned 2.6.1." Also name the
   script/path used for the live run; if it is local-only, say so.
7. **Section 6.4.** Add the CI run URL and date. Name the jobs that passed and
   keep the macOS flake outside the claim.
8. **New Appendix C (or a short subsection after Section 6), deployment.** Add a five-line topology paragraph: Render web
   service, managed PostgreSQL, multi-replica convergence refresh, no seeded
   accounts, admin promotion via `pinpoint-admin --promote-email` plus
   `DATABASE_URL`. The prior progress page had a deployment/status section; the
   report currently has none.
9. **Section 8, traceability.** Replace the prose table with:
   `| FR | Requirement (short) | Status | Evidence |`, where status is
   `Live / Partial / Deferred / Not in v2.6.1`. At minimum cover FR-01, FR-02,
   FR-03/04, FR-05, FR-06-09, FR-13/14, FR-23-27, FR-29, FR-30, FR-34 and the
   new v2.6.1 rows (private trail, private notes, account deletion, diagnostics/
   admin gate, offline web install, signed APK).
   Add a "Deferred / not evidenced in v2.6.1" list: friend-visible trails and
   corridors, background tracking, push, OAuth login wiring, passkeys/magic
   links, email password reset, web MFA enrolment, native photos, offline web
   routing, admin HTTP bootstrap, E2E encryption (FR-28).
10. **Section 9, limits.** Convert to
    `| Limit | Impact | Closure / next step | When |`. Add the web freshness
    badge and main-web check-in gaps; keep the macOS flake but mark it "not on the
    demo path".
11. **Section 10, next steps.** Keep the eight items but group them into three
    windows with exit evidence, for example:
    - Next 4 weeks: admin bootstrap, web MFA enrolment, email recovery. Exit:
      a promoted account without SQL, enrolment test, reset token test.
    - Next 8 weeks: offline web routing, native photo picker, shared-note
      consent. Exit: offline route check on the web, photo upload on the APK.
    - Next 12 weeks: replace the per-request convergence refresh, load test,
      deterministic CI. Exit: load report and green matrix.
12. **Definition of done.** Add five bullets: gate green; live functional
    checks green; APK signature verified; CI green; no claim outside section 9.
    This is the prior "gates before production" element in smaller form.
13. **References.** Add ADR-0006/0007/0012/0019/0020/0021, SDLC-15,
    `tests/contract.rs`, `tests/location_consent.rs`, `tests/today.rs`,
    `.github/workflows`, live `/health`.
14. **Footer.** Align the screenshot versions: README presents the assets as current; the report footer says the native screenshot is the v2.6.0 theme
    build. State which is which or recapture.

#### 2.2 `Demo-Script.md`

1. **Architecture beat (extend the opening to 60 seconds).** Show
   `slides.html` slides 4-5 or the report section 3 diagram, then `/health`:
   "One Rust API, PostgreSQL authoritative, three clients, native map server.
   Every request passes the same server checks; the client never decides
   access." Do not run Docker; the live system is Render.
2. **Optional security proof (60-90 seconds, after the consent story or before
   the close).** The prior 15-minute script spent five minutes on this; the
   Midterm 2 slot is shorter, so use a compact table:
   | Claim | Do | Expected |
   |---|---|---|
   | Friendship is not consent | Before B shares, A reloads; friend drawer is empty | empty list |
   | Fail closed | B pauses/revokes; A reloads | B absent |
   | CSRF | A DevTools: `fetch('/api/v1/locations/me',{method:'POST',credentials:'same-origin',headers:{'Content-Type':'application/json'},body:'{}'})` | `403 CSRF_FAILED` |
   | Session revocation | Account -> active sessions -> Revoke / Sign out everywhere | revoked browser's next request `401` |
   | Cookie / CSP | DevTools -> Application -> Cookies and Network -> response headers | `session_id` is HttpOnly + SameSite; `Content-Security-Policy` present; no third-party scripts |
   | Owner-only write | `cargo test --test location_consent` locally, or a two-account live check | `400 SHARE_NOT_FOUND` (the API uses 400, not 404) |
   The owner-only row can be shown as test evidence rather than a live attack.
   Audit is only demoable after admin promotion; otherwise point at `Admin-Demo.md`
   and the append-only audit test. If the
   assessment explicitly requires live attacks, port the existing two-account
   checks into the demo script; do not hand-wave "the tests cover it".
3. **Sessions step (15 seconds, core or optional).** Account -> active
   sessions -> show the list -> Revoke one or Sign out everywhere. The report
   claims this; the prior demo showed it; the current script does not.
4. **Check-ins step (15 seconds, phone, optional).** On the native client open
   "Trips & check-ins", create one, and say it is owner-only. If the phone step
   is already tight, add one sentence to "what not to claim": "Check-ins are
   API plus native Trips; the main web app has no check-in tab."
5. **Close (30 seconds).** End on report section 9/10, the CI page or the
   release page, not only `/health`. Say the next step in one sentence.
6. **Pre-flight.** Add: open the deck PDF backup; decide whether the security
   proof is in or out; verify `/health`; confirm the report in the folder is
   the current PDF.
7. **Expected values.** Add the `403 CSRF_FAILED` and `400 SHARE_NOT_FOUND`
   rows if the security proof is kept.
8. **Fallbacks.** Add "if asked for architecture, show slides 4-5; if asked to
   prove security, show the table above and the named test files."

#### 2.3 `Presentation.md` and `slides.html`

1. **Timing.** The header (~8 minutes) now matches the per-slide timings: they sum to 7:55 including the 110 s demo. Keep the report's "8-minute run" consistent and recheck after any slide edit.
2. **Slide 4.** Add check-ins/emergencies and freshness (with the native-only
   qualifier), or remove the implication that they are part of the web demo.
   Keep "no continuous background tracking" explicit.
3. **Slide 6.** Add a "proved by" footnote mapping each claim to a test:
   sessions/CSRF -> `tests/contract.rs`; consent/precision -> 
   `tests/location_consent.rs`; trail/notes -> `tests/today.rs`; admin gate ->
   `tests/router_probe.rs`. This is the control-to-evidence element the prior
   speech had (SC-01..SC-06).
4. **Slide 10.** The 14/14 caveat is now in the notes; keep it. Add the CI URL and "matrix: report section 8", and label the earlier 24/24 run as v2.5.2.
5. **Slide 12.** Add one sentence: "Not production-ready: admin bootstrap,
   recovery, offline routing, native photos, load testing and CI determinism
   remain." The Q&A says it; the slide does not.
6. **Q&A.** `Presentation.md` now links the 20-question `Q-and-A.md`; add the four missing answers there (traceability matrix, freshness, check-in tab, no live attack demo). The current bank does not answer the matrix or freshness question.
7. **Visuals.** Add asset filenames to each slide's "Visual" line where an
   asset exists (slides 7, 8, 9 already have them; the others describe boxes).
   This is optional but makes the deck rebuildable.
8. **Speech.** Do not duplicate `Presentation.md` into a word-counted
   `Speech.md` unless the course requires a transcript. The prior speech page
   was a separate artifact; the notes here are already written to be spoken.

#### 2.4 `README.md`

1. **Package table.** Add the files that are now in the folder but not listed:
   `Checklist.md`, `Handout.md`, `Admin-Demo.md`, `Q-and-A.md`, `Midterm2-Report.pdf`, and `reviews/` (mark reviews as internal, not submitted). Distinguish the two
   PDFs: `Pinpoint-Midterm2.pdf` is the deck export; `Midterm2-Report.pdf` is
   the report export.
2. **Submission order.** Add one line: report PDF, deck PDF, demo script,
   checklist. The checklist already lists these; the README should match.
3. **Screenshot rebuild.** The README points at temp scripts on the author's
   machine. Either commit them under `docs/midterm2/tools/` or state
   "screenshots are archival, captured 18 November; the capture scripts are not
   committed." The prior task's evidence was reproducible; an assessor cannot
   rerun a temp path.
4. **Version note.** Say which asset is v2.6.0 versus v2.6.1, matching the
   report footer.
5. **Before presenting.** Add: open the deck PDF backup; decide whether the
   security proof is in the run; read report section 9; check the admin
   caveat.
6. **Claim hygiene.** "No seeded users, demo pins or shared passwords in the
   repository" is too broad: `tests/live_api.rs` still documents the old Go API
   and `alice@example.com / DemoPass123!`. Either update that ignored test or
   narrow the README sentence to "not used by the live demo; test fixtures are
   local only."

#### 2.5 `Checklist.md`, `Handout.md`, `Admin-Demo.md` (if submitted)

- Checklist section 1 should list `Handout.md`, `Admin-Demo.md` and `Q-and-A.md` if they are
  part of the package; section 9 should point to the rewritten report section 8.
- Handout repeats "14/14" without the harness caveat; keep it consistent with
  the report. Add the freshness/check-in qualifiers to its "Known limits".
- Admin-Demo is good and should be linked from the demo script's admin section;
  it already gives the exact `403 FORBIDDEN` role-gate check.
- Both `Checklist.md` and `Handout.md` were untracked when this review was written; commit them
  with the package or remove them from the submission list.

### 3. Wiki pages to update (do not edit here)

#### P0 - the wiki currently contradicts v2.6.1

| Page | What is wrong | Exact update |
|---|---|---|
| `Task1-November-Project-Progress-And-Plan.md` | Says Rust does not compile (39 errors), has no Rust tests and no Rust CI job; the bottom line calls it a non-compiling scaffold. v2.6.1 is a live Rust deployment with 328 tests and a signed APK. | Add a dated banner: "Historical snapshot as of 4 November 2026; current status is v2.6.1, see `docs/midterm2/README.md`." Keep the 4 November evidence, but correct the bottom line and the "Plan for the coming months" status. |
| `SDLC-15-Traceability-Matrix.md` | FR-24/25/26 still say handlers/tests pending; FR-13/14 point at Kotlin MapLibre; FR-30 says Kotlin + Rust dual apps; the deferred list says all movement trails are out of scope; test evidence is stale. | Reconcile FR-25/26 to `tests/contract.rs` + `tests/router_probe.rs::session_list_and_revoke_flow` + `tests/account_delete.rs`; mark FR-24 design/schema-only and FR-27 login-only (no web enrolment); FR-13/14 to `src/offline_install.rs`/`src/tilepacks.rs` + web OPFS + `pinpoint-maps`; FR-30 to one Rust APK + native map server. Add rows for the private trail (`/locations/history`, `tests/today.rs`), private notes (`pinpoint_place_notes`, `tests/today.rs`), account deletion (`tests/account_delete.rs`), diagnostics/admin gate (`tests/router_probe.rs`), offline web (7/7) and the signed APK. Replace "movement trails" in the deferred list with "friend-visible trails/corridors and background tracking"; state that the owner-only 24-hour trail is delivered. Add a "v2.6.1 snapshot; report section 8 mirrors this" note. |
| `How-To-Mvp-Demo-Script.md` | 15-minute FastAPI MVP with `demo_parent`/`demo_child`, `demo_security.sh`, 140 Python tests and Flutter next steps. It is not the current demo. | Add a top banner: "Historical MVP script; current script: `docs/midterm2/Demo-Script.md`." Keep the security section as the model for the missing Midterm 2 security beat. |
| `How-To-Mvp-Presentation-Speech.md` | 11 slides, 158 unit + 17 integration tests, JWT refresh tokens, Flutter/October roadmap. It is not the current talk. | Add a top banner: "Historical MVP speech; current deck and notes: `docs/midterm2/Presentation.md`." Do not copy the old numbers into the Midterm 2 deck. |

#### P1 - scope and evidence drift

| Page | What is wrong | Exact update |
|---|---|---|
| `SDLC-03-Functional-Requirements.md` | Non-goals explicitly list "Trails"; FR-13/14 describe Kotlin MapLibre bbox packs, not country packs + OPFS; no FR for notes or the private trail. | Change "Trails" to "continuous/background trails, friend-visible trails, heatmaps"; add FR-35 (private 24-hour owner-only trail, 7-day retention) and FR-36 (private place notes, JPEG/PNG, size bound, owner-only); update FR-13/14 to the delivered web OPFS + native map server story. |
| `SDLC-01-Business-Requirements.md` | Out-of-scope lists movement trails; success criteria still say FR-01..FR-22 on web + Android and `docker compose up`. | Remove the private trail from out-of-scope (keep continuous/background and friend-visible trails); update success criteria to the current FR set (including the new trail/notes rows) and the live Render deployment. |
| `SDLC-02-Scope-And-Assumptions.md` | Out of scope includes live trails and check-ins; dependencies still name the Go API and Python alt API; offline scope says shell only. | Keep background location, friend-visible trails and push out of scope; move private trail + check-ins into scope; replace Go/Python dependencies with the Rust API and archived stacks; update offline to OPFS map/search + native packs. |
| `SDLC-04-Non-Functional-Requirements.md` | NFR-04 assumes Compose; NFR-08 says web is shell-only offline; NFR-10 says zero-dependency vanilla JS; NFR-13 says Go + Python backends; NFR-14 says latest-only. | Update NFR-04 to the Render service and local Compose path; NFR-08 to OPFS pack + offline search; NFR-10 to vendored MapLibre/PMTiles; NFR-13 to the Rust API; NFR-14 to latest location + 24 h visible/7 d retained owner-only trail. |
| `SDLC-10-Security-And-Privacy.md` | Says "no location history server-side" and "friend locations latest-only"; the data table has no trail/notes retention. | Update the controls and data table: owner-only trail (24 h visible, 7 d retained), private notes, and the same "no friend data to OSM services" rule. Clarify that the service worker still must not cache friend locations; offline packs are map data. |
| `SDLC-11-QA-And-Verification.md` | Unit layer is Go/Python; no Rust gate, live/browser/offline run or APK check. | Replace with the Rust gate (`fmt`, `clippy`, `build/test --locked`), 328 library tests + 24 binaries, live 14/14, UI 9/9, offline 7/7, APK signature check, macOS flake. |
| `SDLC-12-Deployment-And-Operations.md` | Environments are Go/Python/Compose with seeded demo credentials; no Render or APK. | Add the v2.6.1 live environment (Render + managed Postgres, `/health`, multi-replica, no seeds, admin promotion), the release/APK artifact and the current CI jobs. Mark the Go/Python sections historical. |
| `Evidence-Index.md`, `Evidence-Security-Test-Report.md`, `Evidence-Web-Client-E2e.md` | 140 Python tests/97% coverage and the old web client; not the v2.6.1 evidence. | Add a banner "historical September MVP evidence" and link report section 6, or regenerate the evidence for the Rust suites. |
| `How-To-Implementation-Plan.md` | Task board and evidence still reference `backend/app`, Go stores and the September MVP; Task 9 is "Prepared". | Add a v2.6.1 status column or a top banner pointing to `docs/midterm2/README.md`; mark the old task evidence historical. |
| `How-To-Development-Plan-October-December.md` | Promises Flutter, Celery/FCM, JWT/EdDSA and a January/February plan that no longer matches the Rust direction. | Mark historical and link report section 10; do not present it as the current plan. |

#### P2 - consistency and navigation

| Page | What to do |
|---|---|
| `Architecture-Building-Block-View.md`, `Architecture-Runtime-View.md`, `Architecture-Deployment-View.md` | Either update the FastAPI/Go/Python diagrams to the Rust API + web/native/native map server, or label them "as built September MVP" and link report section 3. |
| `Architecture-Movement-Trails-And-Search-Corridors.md`, `Architecture-Privacy-And-Data-Handling.md` | Mark the owner-only 24 h trail as delivered; keep friend-visible trails, corridors and mosaics deferred. Update retention text. |
| `Database-Schema.md` | No `pinpoint_location_history` or `pinpoint_place_notes`; update to migration 16 or label the page a target design. |
| `Home.md`, `_Sidebar.md` | Add a "Midterm 2" link (wiki landing page or `docs/midterm2/README.md`) so the wiki does not present Task 1 as the current package. |
| `Release-Plan.md`, `Roadmap.md`, `Planned-Tasks.md` | Check for Flutter/background/push/JWT promises; align with report section 10 or label historical. |

### 4. Smallest complete set before the defence

1. Report: author, progress table, scope rows for freshness/check-ins, section 8
   keyed to FR IDs, 14/14 wording, deployment paragraph, risk/next-step tables.
2. Demo: architecture beat, optional security proof, sessions step, close on
   evidence.
3. Deck: control-to-test footnote, honest limits, Q&A rows.
4. README: list every file in the folder, distinguish the two PDFs, narrow the
   "no credentials in the repo" sentence.
5. Wiki: add the P0 banners/updates above; the rest can follow the thesis
   refresh.

### 5. Do not add

- Do not duplicate the whole SDLC-15 matrix in the report; one status table plus
  the SDLC link is enough.
- Do not add a new security script unless the slot has time. The evidence table
  plus one live CSRF check restores the prior structure without another
  artifact; port the two-account checks only if the assessment explicitly
  requires live attacks.
- Do not add a separate speech transcript unless the course requires one.
- Do not claim a main-web freshness badge or a main-web check-in tab: the main
  app has neither. Say "native badge" or "native Trips" instead.
