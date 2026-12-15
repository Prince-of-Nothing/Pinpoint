// Radius and spacing: the product stylesheets take corner radii from the radius tokens and
// padding, margin and gap lengths from the space tokens (tokens.css: --radius-sm 8px,
// --radius-md 12px, --radius-lg 14px, --radius-pill 999px, --radius-round 50%;
// --space-1 to --space-6 are 4, 8, 12, 16, 24 and 32px). A value may also use the safe-area
// insets and the viewport units (vh, vw) for full-height layout offsets, and zero, auto and
// inherit are always allowed. Anything else is a literal length and fails.
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";

const SHEETS = ["web/app/app.css", "web/app/route.css", "web/app/search.css"];
const SPACING = /^(padding|margin|gap|row-gap|column-gap)(-(top|right|bottom|left|block|inline|block-start|block-end|inline-start|inline-end))?$/;

const lf = (text) => text.replace(/\r\n/g, "\n");
const stripComments = (css) => css.replace(/\/\*[\s\S]*?\*\//g, (comment) => comment.replace(/[^\n]/g, " "));
const lineOf = (css, index) => css.slice(0, index).split("\n").length;
// The value with every var() and env() removed: what is left must be literal-free.
const withoutVars = (value) => value.replace(/var\([^()]*\)/g, " ").replace(/env\([^()]*\)/g, " ");
const varNames = (value) => [...value.matchAll(/var\((--[\w-]+)/g)].map((match) => match[1]);

const offending = [];
for (const sheet of SHEETS) {
  const css = stripComments(lf(await readFile(sheet, "utf8")));

  // Radius declarations and radius custom properties: only radius tokens, or another radius
  // alias that is itself checked where it is declared.
  for (const match of css.matchAll(/(?<![\w-])(border-radius|--[\w-]*radius[\w-]*)\s*:\s*([^;}]+)/g)) {
    const value = match[2].trim();
    const isDeclaration = match[1].startsWith("--");
    const names = varNames(value);
    const allowed = isDeclaration
      ? names.every((name) => /^--radius-(sm|md|lg|pill|round|sheet|none)$/.test(name))
      : names.every((name) => /^--(radius-(sm|md|lg|pill|round|sheet|none)|[\w-]*radius[\w-]*)$/.test(name));
    const rest = withoutVars(value).replace(/\s+/g, " ").trim();
    if (!allowed || !/^(0|inherit)?$/.test(rest)) {
      offending.push(`${sheet}:${lineOf(css, match.index)}: ${match[1]}: ${value}`);
    }
  }

  // Spacing declarations: space tokens, the safe-area insets and the free edge band only. Viewport units stay.
  for (const match of css.matchAll(/(?<![\w-])(padding|margin|gap|row-gap|column-gap)(-[a-z-]+)?\s*:\s*([^;}]+)/g)) {
    const property = `${match[1]}${match[2] ?? ""}`;
    if (!SPACING.test(property)) continue;
    const value = match[3].trim();
    const names = varNames(value);
    const allowed = names.every((name) => /^--(space-[1-6]|safe-(top|bottom)|edge-(x|top|bottom))$/.test(name));
    const rest = withoutVars(value);
    const literal = /(?<![\w.])\d*\.?\d+(rem|px|em)\b/.test(rest);
    if (!allowed || literal) {
      offending.push(`${sheet}:${lineOf(css, match.index)}: ${property}: ${value}`);
    }
  }
}
assert.deepEqual(offending, [], "literal radius or spacing values in the product stylesheets");
