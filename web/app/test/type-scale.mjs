// Type scale: the product stylesheets set font sizes only from the six steps in tokens.css
// (--type-caption 12px, --type-label 14px, --type-body 15px, --type-body-lg 17px,
// --type-title 20px, --type-display 26px). Two shapes are allowed on purpose: the
// responsive display clamp() on the sign-in and map titles, and the calc() that sizes map
// pin labels from the pin. Anything else is a literal size and fails.
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";

const SHEETS = ["web/app/app.css", "web/app/route.css", "web/app/search.css"];
const STEP_VAR = /^var\(--type-(caption|label|body|body-lg|title|display)\)$/;
const ALLOWED = [STEP_VAR, /^var\(--map-label-size\)$/, /^clamp\(/, /^calc\(var\(--map-pin-size\) \* 0\.\d+\)$/];

const lf = (text) => text.replace(/\r\n/g, "\n");
const stripComments = (css) => css.replace(/\/\*[\s\S]*?\*\//g, (comment) => comment.replace(/[^\n]/g, " "));

const offending = [];
for (const sheet of SHEETS) {
  const css = stripComments(lf(await readFile(sheet, "utf8")));
  for (const match of css.matchAll(/font-size\s*:\s*([^;}]+)/g)) {
    const value = match[1].trim();
    if (!ALLOWED.some((pattern) => pattern.test(value))) {
      const line = css.slice(0, match.index).split("\n").length;
      offending.push(`${sheet}:${line}: font-size: ${value}`);
    }
  }
  // The font shorthand must not carry a literal size either: `font: 0.95rem/1.45 ...`.
  for (const match of css.matchAll(/(?:^|[\s{;])font\s*:\s*([^;}]+)/g)) {
    const value = match[1].trim();
    if (/^[\d.]+(rem|px|em)\b/.test(value)) {
      const line = css.slice(0, match.index).split("\n").length;
      offending.push(`${sheet}:${line}: font: ${value}`);
    }
  }
}
assert.deepEqual(offending, [], "literal font sizes in the product stylesheets");

// The steps themselves are the token values, so the scale cannot drift from the source.
const tokens = lf(await readFile("web/app/tokens.css", "utf8"));
const steps = {
  caption: "12px",
  label: "14px",
  body: "15px",
  "body-lg": "17px",
  title: "20px",
  display: "26px",
};
for (const [name, value] of Object.entries(steps)) {
  assert.match(tokens, new RegExp(`--type-${name}: calc\\(${value} \\* var\\(--text-scale, 1\\)\\);`), `tokens.css must set --type-${name} to ${value} times the text size`);
}
