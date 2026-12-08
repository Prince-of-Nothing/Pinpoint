# Chip

## Name
Chip

## Purpose
A compact choice or filter, such as a map category ("Food", "Cafe") or a status label.

## Anatomy
A rounded pill with a label, on a floating surface or a card. A selectable chip has a fill that
changes when chosen.

## Variants
- **Action chip**: a tap runs a search or opens a result (the map category chips).
- **Selectable chip**: a filter that stays on (not used yet).
- **Status chip**: a read-only label (use the badge spec instead).

## States
Default, hover, focus (2 px accent ring), selected (selectable only), disabled (not used).

## Behaviour
A tap runs the chip's action once. Chips wrap onto more rows as needed; no sideways scroll.

## Content
One or two words, sentence case.

## Accessibility
- The label is the name.
- The chip's text passes 4.5:1 on the floating surface.

Known gap: the native map category chips are 40 pt tall, below the 44 pt target. Raise them to
44 pt.

## Responsive
Chips wrap on every width. On phones the map chips fill the top band of the map.

## Tokens
Colour: --float-fill (native), --control-border (edge), --text. Radius: --radius-lg (native
chips use the radius-lg token). Space: 8 pt between chips.

## Related
Button (an action), segmented control (choices), badge (a read-only status).
