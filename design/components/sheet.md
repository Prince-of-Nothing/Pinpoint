# Sheet

## Name
Sheet

## Purpose
A focused task that floats over the current screen and closes back to it: share a location with
one friend, plan a route, or navigate from the menu drawer.

## Anatomy
A surface (see surface), a title row (a title on the left, a round close control on the right),
and a body that scrolls when it is taller than its limit. The web drawer is a bottom sheet.

## Variants
- **Floating sheet**: the share and route sheets, in a card over the map.
- **Drawer**: the navigation drawer. A bottom sheet on phones, a right column on desktop.

## States
Open, closing, dragging (web: the grab handle), focus (the sheet's first control takes focus when
it opens; close returns focus to the control that opened it).

## Behaviour
Opening a sheet closes the others. Escape and the close control dismiss it. A click outside a
floating sheet dismisses it on web. The sheet gate blocks input to the map behind an open sheet.
Destructive actions inside a sheet ask first (stop sharing asks).

## Content
A title that names the task: "Share with <name>", "Route", "More". Body text is short.

## Accessibility
- The sheet has a title; the close control is named "×" (native) and "Close" (web, visible
  label). The close control is a 44 pt target.
- Focus moves into the sheet when it opens, and back to the opener when it closes.
- The map behind an open sheet is not reachable by keyboard.

Known gap: the native close glyph is "×" with no spoken name beyond the glyph. Name it "Close".

## Responsive
Phones: floating sheets are 12 pt inset from the edges; the drawer is a bottom sheet with its
grab handle. Desktop: sheets are 360 to 380 pt wide; the drawer is a 380 pt column.

## Tokens
Radius: --radius-lg (sheet, drawer). Padding: --space-4. Colour: --glass-strong (web), PANEL
(native), --border, --shadow. Type: BODY_LG title (17 pt).

## Related
Surface (the sheet's frame), button (close and actions), tab bar (hidden while a sheet is open).
