# Button

## Name
Button

## Purpose
Starts one action the user chooses: save, send, delete, close, or open a screen.

## Anatomy
A label (text, or one glyph for the icon variant) inside a filled or outlined container. No
icon-and-label pairs in this version.

## Variants
- **Primary**: the single accent action of a screen. Accent fill, accent ink text.
- **Secondary**: an outline on the page. Transparent fill, text colour, control-border edge.
- **Danger**: a destructive action (emergency alert, stop sharing, delete account, sign out).
  Danger fill, accent ink text in both themes.
- **Ghost**: text only, for a low-emphasis action. Accent text, no edge.
- **Icon**: a round 44 pt control holding one glyph (close, map tools). Floating surface fill.

A screen has one primary button. Five variants is the limit.

## States
Default, hover (web: slight brightness), focus (2 px accent ring, offset 2 px), pressed (native:
focused fill), disabled (native: egui disabled look; web: the disabled attribute), loading (not
yet specified).

## Behaviour
A click or tap runs the action once. A destructive action is confirmed in the flow that owns it
(the emergency alert asks twice). Keyboard: Enter and Space press a focused button.

## Content
Short verbs in sentence case: "Save sharing", "Stop sharing", "Send emergency alert". No more
than about 24 characters on one line.

## Accessibility
- Every button has a visible text name, or an accessible name on the icon variant.
- Primary and secondary tap targets are at least 44 pt tall. Native: `interact_size` is 44 pt.
- Focus is a 2 px accent ring, visible on every variant.
- Text on a fill passes 4.5:1 (accent ink on accent and on danger, both themes; a test checks it).
- Secondary edges are control-border, 3:1 on the panel.

Known gap: the native icon variant and the web icon-btn are 44 pt; the map icon controls on
phones are 40 px on web (`.map-topbar .icon-btn`).

## Responsive
Phones: buttons in a row wrap, and the sign-in row stacks at 520 px and below. Desktop: the same
size; sheets keep their buttons in one row.

## Tokens
Colour: --accent, --accent-ink, --danger, --control-border, --text, --float-fill (native).
Space: --space-2, --space-3 (web padding). Type: --type-label. Radius: --radius-md (native),
--radius-pill (web, which renders buttons pill-shaped; see the known gap below).

Known gap: web buttons are pill-shaped (an override in app.css), while native buttons use the
medium radius. One of the two should change.

## Related
Segmented control (a group of selectable buttons), sheet (its close and actions), chip (a
selectable filter, not an action).
