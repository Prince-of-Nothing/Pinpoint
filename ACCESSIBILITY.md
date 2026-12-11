# Accessibility

Pinpoint should work for people who use screen readers, the keyboard, larger text
or high-contrast settings. This page states the target, what has been checked,
and what is still broken. It does not claim conformance that has not been tested.

**Status:** Pinpoint does not yet meet WCAG 2.1 AA on its native clients. The
web client is in better shape. The Android client cannot be used with TalkBack
yet, so the store listing must not claim accessibility until that is fixed.

## Target

- **WCAG 2.1 Level AA** for the web client and the native clients.
- **Project bar, stricter than AA:** touch targets of at least 44 pt. (In WCAG 2.1,
  the 44 x 44 px target size is Level AAA, criterion 2.5.5. The AA target size
  rule arrived in WCAG 2.2 at 24 x 24 px.)
- **Contrast:** 4.5:1 for text, 3:1 for control borders and focus indicators.

## What has been checked

A read-only review of the code on `main` (commit `9dfa18d`, 27 November 2026)
found the gaps listed below under "Known gaps", and the fixes listed under
"Fixed since the review" were made after it.

- **Web sign-in screen:** automated axe-core scan with zero violations, in light
  and dark themes, at 360 x 800 and 1280 x 800.
- **Web code:** form inputs are wrapped in labels, icon buttons have names, status
  messages use `aria-live`, `:focus-visible` outlines are set, Escape closes sheets,
  search results use the arrow keys, and `prefers-reduced-motion` is honoured.
- **Native code:** tab labels are 14 pt, tab targets are 48 pt tall, and the map icon
  buttons and the safety number button are named.
- **Colour contrast:** computed for the palette pairs in `src/ui/theme.rs` and
  `web/app/app.css`, in both themes. A test reads `app.css` so the web and native
  palettes cannot drift apart silently. Unit tests also check the focus surface,
  the control edges and the light muted text.

**Not yet checked:** TalkBack on a device, NVDA on Windows, Orca on Linux, the
signed-in web UI (it needs a server with data), 200% zoom and 320 px reflow on
the web, and the Windows build.

## Fixed since the review

Made on `Beta` in December 2026. They are covered by unit tests and the gate,
but **not yet checked on a device or with a screen reader**.

- Native: a focused or pressed button keeps readable text. Its focus is a 2 px
  accent ring. Text field and outline button edges reach 3:1 in both themes.
- Native: light-theme muted text reaches 4.5:1 on the page.
- Native: sign-in, registration, recovery, PIN, MFA, password change, passphrase,
  emergency, share label, sharing duration and the admin email field have a visible
  name, linked to the field. The placeholder is no longer the only label there.
- Native: keyboard focus is visible on the painted phone tabs and on the map icon
  buttons.
- Native: the selected phone tab, and the Friends or Sharing switch, are announced
  as selected.
- Native: the back, menu and account buttons have spoken names. The account button
  says whose menu it opens.
- Native: live strip chips say "Live" and are 44 pt tall. The safety info button is
  44 pt.
- Native: each sharing row names the share its buttons act on. Delete asks before it
  stops a share. Precision and expiry are written in words.
- Native: the remaining text fields have a visible name linked to the field: server
  address, bookmarks, Friends username and nickname, kiosk, places, today, tracks,
  trips, and the map publish fields.
- Native: text that was 10 pt is 12 pt. The map label size is a user setting from 10 to 18 pt, 12 pt by default.
- Native: the "Send emergency alert" label is dark on the danger colour in the dark
  theme. The web "Delete my account" label is dark too.
- Web: the travel-mode buttons announce their pressed state. The map menu uses plain
  buttons. The search box has a visible focus outline. Mobile tab labels are 14 px.
  Search icon buttons on phones are 44 px.
- Android: the offline-map close button is announced as "Close map", its visible name.
- Web: the route progress panel is a named region. The map keeps the region MapLibre gives
  its own canvas, so it gets no second one with the same name. Tests check both.

## Known gaps

### Blocking for Android

- **TalkBack reads none of the native (egui) screens yet.** A GameActivity spike is
  committed (ADR-0031, proposed). It has not been built with the Android NDK or run on
  a device, so TalkBack is unverified. Until the device gate in ADR-0031 passes, the
  store listing must not claim accessibility.
- **Text size follows the Android font-size setting through the zoom factor.** `src/ui/theme.rs` zooms the whole interface by the system text scale, capped at 1.5, so text and touch targets grow together. It has not been checked on a device at 100%, 150% or 200% system text size. The cap is below the 200% that WCAG 2.1 criterion 1.4.4 (Resize text) asks for, so the cap needs an owner decision.

### Native client

- The chat draft and the two map search bars name themselves for screen readers but
  show no visible label, because their placeholder is their only hint.

### Web client

- 200% zoom and 320 px reflow are not checked yet. The signed-in views are not scanned
  with axe-core.

## Planned order

1. Android: build the GameActivity spike with the NDK, test it with TalkBack on a device,
   then accept or reject ADR-0031. If it fails, use the WebView route.
2. Check NVDA, Orca, 200% zoom, 320 px reflow and the signed-in web views.

## Reporting an accessibility problem

Open an issue with the **Accessibility problem** template. Include the platform, the
assistive technology or input method you used, the steps, and what you expected.
Check the known gaps above first. Security problems go to [SECURITY.md](SECURITY.md),
not to public issues.

## Keeping this page current

Update this page when a gap is fixed, when a new check is run, or when the status
changes. Keep the dates of each review so readers know how old the findings are.
