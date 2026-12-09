# Field

## Name
Field

## Purpose
Collects one piece of text from the user: an email, a password, a label, a search.

## Anatomy
A visible name above the field, the field itself (an input with an edge), and an optional helper
line below. The placeholder is never the only label.

## Variants
- **Text**: one line.
- **Password**: masked, with its own "show" control where the screen offers one.
- **Search**: a text field with a leading icon and a clear control, on a floating surface.

## States
Default, focus (2 px accent ring; web: the input border takes the accent), filled, error (a
caption in the danger colour below the field), disabled (not used).

## Behaviour
Enter submits the form on sign-in and search. The label stays visible while the field has text.

## Content
A short name in sentence case: "Email", "Password", "Authenticator code (if MFA is on)".
Helper and error lines name what to change.

## Accessibility
- The name is linked to the field (native: labelled_by; web: a label element wraps the input).
- The field's edge reaches 3:1 on its surface (control-border).
- Error text is announced when it appears (web: aria-live).

Known gap: web inputs use --border for their edge, which is below 3:1. They should use
--control-border.

## Responsive
Fields fill the width of their form. On phones the form uses the full width with 16 pt padding.
Inputs are 46 px tall on web (the auth form) and at least 44 pt natively.

## Tokens
Colour: --panel-2 (fill), --control-border (edge), --text, --muted (name and helper), --danger
(error). Space: --space-2 between the name and the field. Radius: --radius-md (native).

## Related
Button (the form's submit), segmented control (a choice, not text), surface (the form's card).
