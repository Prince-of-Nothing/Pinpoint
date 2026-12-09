# Segmented control

## Name
Segmented control

## Purpose
Choose one value from a few related options shown together: a travel mode, a sharing precision,
a sharing duration.

## Anatomy
A row of two to five buttons with one selected. The selected option has the accent treatment.

## Variants
- **Single choice** (the usual case): one option selected at a time.
- **Toggle set** (not used yet): several selected. Use checkboxes instead.

Limit: five options. More than five is a select or a list.

## States
Default, selected (accent fill, accent ink), hover, focus (2 px accent ring), disabled (an option
that does not apply is disabled, with its reason in the caption).

## Behaviour
Tapping an option selects it and clears the rest. Arrow keys move between options in a group
(web: the buttons in a travel-mode group; native: egui's selectable buttons take Tab).

## Content
One or two words per option: "Car", "Walk", "Bike"; "Exact", "Approximate", "City only";
"1 h", "8 h", "7 days".

## Accessibility
- The selected option is announced as selected (web: aria-pressed; native: the selectable state).
- Each option has a visible name.
- The group has a visible label above it (a field label).

Known gap: the web travel-mode group is not yet a single labelled group with arrow-key movement.

## Responsive
Options wrap onto a second row on phones; they do not shrink below 44 pt tall.

## Tokens
Colour: --accent (selected fill), --accent-ink, --control-border (unselected edge). Space:
--space-2 between options. Type: --type-label.

## Related
Button (the options are buttons), chip (a filter, not a choice), field (the group's label).
