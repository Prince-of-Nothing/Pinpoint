# Surface

## Name
Surface

## Purpose
A container that groups related content on a page or a map, so its contents read as one thing.

## Anatomy
A fill (the panel colour), an edge (one border, the divider colour), a radius, optional elevation
(shadow), and padding inside. Cards and sheets are surfaces; the page background is not.

## Variants
- **Card**: a panel on the page. Radius 14 pt native, 0.75rem web. Padding 16 pt (space-4).
- **Floating surface**: a surface over the map (the search bar, map chips, the tab bar). Fill
  is the panel colour at 93 % opacity, with the soft shadow.
- **Sheet**: a floating surface with a title row and a close control. See the sheet spec.

## States
Default; focus-within (a surface holding a focused control shows that control's ring, not its
own); disabled (not used).

## Behaviour
A surface never scrolls by itself; its body scrolls when it has a height limit (sheets, the
drawer). A surface does not take clicks unless it holds a control.

## Content
A card has an optional title (card_title, 17 pt) and a caption line (12 pt, muted).

## Accessibility
- The edge of a surface is a divider and need not reach 3:1; a control's edge must (see field).
- Text on a surface passes 4.5:1 for text and muted text, in both themes.
- A surface is not a landmark; headings give the structure.

## Responsive
Cards fill the width on phones and sit in columns on desktop. Floating surfaces keep an 8 pt
margin from the screen edge.

## Tokens
Colour: --panel, --panel-2, --glass-strong, --border, --shadow (web); PANEL, PANEL_2, BORDER
(native). Radius: --radius-lg (sheets), 14 pt card radius (native). Space: --space-4 padding.

## Related
Sheet (a surface with a close control), field (inside a surface), badge (on a surface).
