# 0035. A Free Band at the Screen Edge, Themes, Fonts and Text Size

Date: 2026-12-15

## Status

Accepted.

## Context

Content ran to the very edge of the window on every client, so buttons sat under notches, rounded
phone corners and the taskbar, and the desktop app had one light and one dark colour set and one
typeface. People also need larger text, a different typeface or a calmer palette, and the desktop
and the web client should offer the same choices.

## Decision

We will keep a free band round the whole window, **2.5%** of its width and height by default, and
let the person choose None, 2.5%, 5% or 10% (Profile and settings; stored in tenths of a percent
as `edge_permille`). In the browser the band is never less than the device's own notch and corner insets (`env(safe-area-inset-*)`); the native phone apps also keep a fixed 28-point strip at the top for the status bar, and nothing extra at the bottom. The desktop
app narrows the area egui draws into in one place (`raw_input_hook`), so every panel, popup and
anchored control stays inside it. The web client sets the same band with `--edge-x`, `--edge-top`
and `--edge-bottom`, insets the app shell by them and makes the shell the containing block for its
fixed controls.

Colour sets are themes in `design/tokens.json`: Limestone (light, default), Forest night, Midnight,
Sand, Ocean and High contrast. `tools/design-tokens/generate.mjs` writes both the web CSS and the
Rust constants, and each theme must meet the contrast targets in a test. The desktop app carries
five typefaces (Ubuntu, Noto Sans, Noto Serif, Atkinson Hyperlegible, Hack), each under the SIL
Open Font License with its licence beside it in `src/ui/fonts/`; the web client uses the fonts the
device already has and downloads nothing. Text size (90 to 130%) scales every type step and the
size of buttons.

Corners follow one rule: a shape inside another has a radius equal to the outer radius minus the
gap between them, so the curves stay concentric; when the gap is as wide as the outer radius the
inner shape may be square. The window's own band is the outer shape: panels sit inside it with the
large radius. Radii come from the tokens only.

## Consequences

Content has less room, most on a small phone at 10%; the default costs 2.5% on each side. Fonts add
about 1.4 MB to the desktop and mobile binaries. A new theme is a new group in the token file and
a line in the theme list. Preferences are saved on the device and never sent to the server.
Android and iOS share the desktop code and so inherit all of it, but neither was built or run where
this was written, and the native bottom inset is not read from the system yet. Modal dialogs in the
web client (the recovery code and the admin console) still cover the whole window.
