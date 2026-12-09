# Badge

## Name
Badge

## Purpose
A small read-only label that shows a status: a request accepted or pending, a share that is live,
a count of unread items.

## Anatomy
A short caption in a rounded outline, with an optional count. No icon in this version.

## Variants
- **Neutral**: the default outline in the text colour.
- **Accepted or pending**: accent text and outline (web: .badge.accepted, .badge.pending).
- **Rejected or error**: danger text and outline (web: .badge.rejected).
- **Live**: the live colour (sunflower) for "shared right now", never for text on a light surface.

## States
Static. A badge does not respond to input.

## Behaviour

## Content
One or two words, sentence case: "Live", "Pending", "Accepted", "Rejected". A count is a number.

## Accessibility
- A badge's words are its text. Colour is never the only signal: the word says the status.
- Text on a badge passes 4.5:1 on its surface.
- The live colour is decoration on a label, not text on a light surface (per the palette rule).

## Responsive
Badges stay on one line; they truncate with an ellipsis rather than wrap.

## Tokens
Colour: --accent, --danger, --live (the live dot only), --muted (neutral). Type: --type-caption.
Radius: --radius-pill. Space: --space-1 padding.

## Related
Chip (selectable or action), surface (a badge sits on one), button (not a badge).
