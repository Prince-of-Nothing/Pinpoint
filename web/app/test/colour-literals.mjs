// Colour literals: the product stylesheets take every colour from the design tokens
// (web/app/tokens.css, generated from design/tokens.json). A literal colour is allowed
// only in tokens.css and in the basemap illustration that app.css brackets with
// /* illustration:start */ and /* illustration:end */. The status-warning token keeps
// text at 4.5:1 and its edges at 3:1 on both themes.
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { render } from "../../../tools/design-tokens/generate.mjs";

const SHEETS = ["web/app/app.css", "web/app/route.css", "web/app/search.css"];
const ILLUSTRATION = /\/\* illustration:start \*\/[\s\S]*?\/\* illustration:end \*\//g;
// A hex colour, rgb()/rgba() or hsl() with a number (not var()-driven hues), outside a word.
const LITERAL = /(^|[^\w-])(#[0-9a-fA-F]{3,8}(?![\w-])|rgba?\(\s*\d|hsla?\(\s*\d)/;

const lf = (text) => text.replace(/\r\n/g, "\n");
const stripComments = (css) => css.replace(/\/\*[\s\S]*?\*\//g, (comment) => comment.replace(/[^\n]/g, " "));

for (const sheet of SHEETS) {
  const raw = lf(await readFile(sheet, "utf8"));
  const markers = raw.match(ILLUSTRATION) ?? [];
  if (sheet === "web/app/app.css") {
    assert.equal(markers.length, 1, "app.css has one illustration block, bracketed by the markers");
  } else {
    assert.equal(markers.length, 0, `${sheet} has no illustration block`);
  }
  // Keep the line numbers: the illustration block is blanked, not removed.
  const product = stripComments(raw.replace(ILLUSTRATION, (block) => block.replace(/[^\n]/g, " ")));
  const offending = product
    .split("\n")
    .map((line, index) => ({ line, number: index + 1 }))
    .filter(({ line }) => LITERAL.test(line));
  assert.deepEqual(
    offending.map(({ line, number }) => `${sheet}:${number}: ${line.trim()}`),
    [],
    `${sheet} has colour literals outside tokens.css`,
  );
}

// The warning token is text-safe and edge-safe on the page and the panel, in both themes.
const { resolved } = render();
const luminance = (hex) => {
  const channel = (value) => {
    const c = Number.parseInt(value, 16) / 255;
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  };
  return (
    0.2126 * channel(hex.slice(1, 3)) + 0.7152 * channel(hex.slice(3, 5)) + 0.0722 * channel(hex.slice(5, 7))
  );
};
const contrast = (a, b) => {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
};
for (const theme of ["light", "dark"]) {
  const warning = resolved[theme]["status-warning"];
  assert.ok(warning, `${theme} has a status-warning colour`);
  for (const surface of ["bg", "panel"]) {
    const ratio = contrast(warning, resolved[theme][surface]);
    assert.ok(ratio >= 3, `${theme} status-warning on ${surface} is ${ratio.toFixed(2)}:1, needs 3:1`);
  }
  const panel = contrast(warning, resolved[theme].panel);
  assert.ok(panel >= 4.5, `${theme} status-warning text on panel is ${panel.toFixed(2)}:1, needs 4.5:1`);
}
