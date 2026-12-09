// Sheet frame: the floating sheet and the bottom drawer share one base in app.css, so their
// surface, border radius, padding and shadow come from the same tokens. Layout (position,
// size, scrolling) stays with each of them.
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";

const css = (await readFile("web/app/app.css", "utf8")).replace(/\r\n/g, "\n").replace(/\/\*[\s\S]*?\*\//g, "");
const blocks = [...css.matchAll(/([^{}]+)\{([^{}]*)\}/g)].map((match) => ({
  selectors: match[1].split(",").map((selector) => selector.trim()),
  body: match[2],
}));

const base = blocks.find((block) => block.selectors.includes(".sheet") && block.selectors.includes(".drawer"));
assert.ok(base, ".sheet and .drawer must share one base block");
assert.match(base.body, /background:\s*var\(--glass-strong\)/, "the shared base takes the floating surface");
assert.match(base.body, /border-radius:\s*var\(--radius-lg\)/, "the shared base takes the sheet radius token");
assert.match(base.body, /padding:\s*var\(--space-4\)/, "the shared base takes the space-4 padding token");
assert.match(base.body, /box-shadow:\s*var\(--shadow\)/, "the shared base takes the shadow token");
