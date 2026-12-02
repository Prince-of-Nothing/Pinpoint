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
found the following. No code was changed.

- **Web sign-in screen:** automated axe-core scan with zero violations, in light
  and dark themes, at 360 x 800 and 1280 x 800.
- **Web code:** form inputs are wrapped in labels, icon buttons have names, status
  messages use `aria-live`, `:focus-visible` outlines are set, Escape closes sheets,
  search results use the arrow keys, and `prefers-reduced-motion` is honoured.
- **Native code:** tab labels are 14 pt, tab targets are 48 pt tall, and the map icon
  buttons and the safety number button are named.
- **Colour contrast:** computed for the palette pairs in `src/ui/theme.rs` and
  `web/app/app.css`, in both themes. A test reads `app.css` so the web and native
  palettes cannot drift apart silently.

**Not yet checked:** TalkBack on a device, NVDA on Windows, Orca on Linux, the
signed-in web UI (it needs a server with data), 200% zoom and 320 px reflow on
the web, and the Windows build.

## Known gaps

### Blocking for Android

- **TalkBack reads none of the native (egui) screens.** Only the offline-map close
  button and the WebView are announced. Fixing this needs a decision on the Android
  approach and a test on a real device before a release.

### Native client (Android and desktop)

- Most text fields use placeholder text as their only label. The placeholder
  disappears once the user types. Field borders are below 3:1 contrast.
- A focused or pressed button can lose its text. On the dark theme, the text colour
  on the accent fill is about 1.35:1.
- White text on the danger colour (emergency alert, delete) is about 2.5:1 on the
  dark theme.
- Keyboard focus is not visible on the hand-painted tab bar and the map icon buttons.
- The selected tab is not announced as selected.
- Icon-only buttons (back, menu, account) have no spoken name.
- Text does not follow the Android font-size setting, and many labels are 10 to 11 pt.

### Web client

- The travel-mode switch uses a tablist with no tab roles and no `aria-selected`.
- Muted text on the default light background is 4.3:1 (needs 4.5:1).
- The "Delete my account" button has white text on the danger colour in the dark theme.
- The main search box has no visible focus outline.
- The map context menu uses menu roles but has no arrow-key handling.

### Minor

- The live status on the live strip is shown only by colour.
- Some targets are below the 44 pt project bar: live strip chips (36 pt), the safety
  info button (28 pt) and web search icon buttons on phones (36 px).
- On Android, the offline-map close button's spoken name differs from its visible label.
- Sharing rows: Pause, Resume and Delete do not name the friend, Delete runs without
  confirmation, and precision and expiry show raw values.
- Mobile tab labels on the web are about 11 px.

## Planned order

1. Android: choose the screen-reader route and test it with TalkBack on a device.
2. Theme: focus text colour, danger text colour, light muted colour, and control
   borders. These are small and covered by the existing palette test.
3. Native widgets: field labels, focus rings, selected-tab state and names.
4. Web: travel-mode tab roles, search focus outline, menu keys.
5. Minor items.

## Reporting an accessibility problem

Open an issue with the **Accessibility problem** template. Include the platform, the
assistive technology or input method you used, the steps, and what you expected.
Check the known gaps above first. Security problems go to [SECURITY.md](SECURITY.md),
not to public issues.

## Keeping this page current

Update this page when a gap is fixed, when a new check is run, or when the status
changes. Keep the dates of each review so readers know how old the findings are.
