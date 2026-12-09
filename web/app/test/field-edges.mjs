// Field edges: a text field's border is the control edge (--control-border), which reaches 3:1
// against its fill in both themes. The divider border (--border) is too faint to mark a field.
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { render } from "../../../tools/design-tokens/generate.mjs";

const css = (await readFile("web/app/app.css", "utf8")).replace(/\r\n/g, "\n").replace(/\/\*[\s\S]*?\*\//g, "");
const blocks = [...css.matchAll(/([^{}]+)\{([^{}]*)\}/g)].map((match) => ({
  selectors: match[1].split(",").map((selector) => selector.trim()),
  body: match[2],
}));

// Every field element that draws a border takes the control edge.
for (const field of ["input", "textarea"]) {
  const rules = blocks.filter((block) => block.selectors.includes(field) && /border\s*:/.test(block.body));
  assert.ok(rules.length > 0, `${field} has a border rule`);
  for (const rule of rules) {
    assert.match(
      rule.body,
      /border:\s*1px solid var\(--control-border\)/,
      `${field} border must use --control-border, not --border`,
    );
  }
}

// The control edge reaches 3:1 on the field fill (--panel-2) and on the page, in both themes.
const { resolved } = render();
const luminance = (hex) => {
  const channel = (value) => {
    const c = Number.parseInt(value, 16) / 255;
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * channel(hex.slice(1, 3)) + 0.7152 * channel(hex.slice(3, 5)) + 0.0722 * channel(hex.slice(5, 7));
};
const contrast = (a, b) => {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
};
for (const theme of ["light", "dark"]) {
  for (const surface of ["panel-2", "bg"]) {
    const ratio = contrast(resolved[theme]["control-border"], resolved[theme][surface]);
    assert.ok(ratio >= 3, `${theme} control edge on ${surface} is ${ratio.toFixed(2)}:1, needs 3:1`);
  }
}
