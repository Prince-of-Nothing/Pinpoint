# Tab bar

## Name
Tab bar

## Purpose
Move between the few top-level screens of the app (Map, People, Today, Chats) from the bottom
of the screen.

## Anatomy
A bar at the bottom of the screen with one tab per screen. Each tab has an icon and a label.
The selected tab is marked by its own fill and by the selected state.

## Variants
- **Phone tab bar** (native and web): four tabs, bottom of the screen.
- **Desktop**: no tab bar; the screens sit in the side column.

## States
Default, selected, focus (2 px accent ring), unread (a count on the tab, where the screen has
unread messages).

## Behaviour
Tapping a tab opens its screen. The tab bar hides while a sheet or the drawer is open
(web: body:has(.drawer.open) hides it). Keyboard: Tab moves between tabs.

## Content
One word per tab, sentence case: "Map", "People", "Today", "Chats".

## Accessibility
- Each tab is a button with its label as its name.
- The selected tab is announced as selected (native: a selected-state label).
- Labels are 14 pt on phones, the label step of the type scale.

## Responsive
Phones: four tabs across the full width. Each tab is at least 48 pt tall (native: TAB_HEIGHT 48
pt; web: .tab min-height 48 px).

## Tokens
Colour: --panel (bar), --accent (selected), --muted (unselected). Type: --type-label. Space:
--space-1 vertical padding.

## Related
Sheet and drawer (they hide the bar), button (the tabs are button-like).
