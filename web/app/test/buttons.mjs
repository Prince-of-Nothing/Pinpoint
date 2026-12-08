// Buttons: one base style with five variants (primary, secondary, danger, ghost, icon). The
// legacy selectors keep their layout role but share the variant's declarations, so a button
// looks the same whichever class it carries. Focus is a 2 px accent ring, and the primary
// tap target is 44 px tall.
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";

const css = (await readFile("web/app/app.css", "utf8")).replace(/\r\n/g, "\n").replace(/\/\*[\s\S]*?\*\//g, "");

// Every selector list in the sheet, as the list of selectors that share one declaration block.
const blocks = [...css.matchAll(/([^{}]+)\{([^{}]*)\}/g)].map((match) => ({
  selectors: match[1].split(",").map((selector) => selector.trim()),
  body: match[2],
}));
const sharing = (selector) => blocks.filter((block) => block.selectors.includes(selector));

for (const variant of ["primary", "secondary", "danger", "ghost", "icon"]) {
  assert.ok(
    blocks.some((block) => block.selectors.includes(`.btn--${variant}`)),
    `app.css must define .btn--${variant}`,
  );
}

// Each legacy selector takes its variant's declarations through a shared block.
const legacy = {
  "button.secondary": "secondary",
  "button.danger": "danger",
  ".icon-btn": "icon",
  ".sos-button": "danger",
};
for (const [selector, variant] of Object.entries(legacy)) {
  assert.ok(
    sharing(selector).some((block) => block.selectors.includes(`.btn--${variant}`)),
    `${selector} must share its declarations with .btn--${variant}`,
  );
}

// The base: one block for every button, with the 44 px primary target.
assert.ok(
  blocks.some((block) => block.selectors.includes("button") && block.selectors.includes(".btn") && /min-height:\s*44px/.test(block.body)),
  "button and .btn share one base block with a 44 px minimum height",
);

// Focus: a 2 px accent ring on every button.
assert.ok(
  blocks.some((block) => block.selectors.some((s) => s.includes("button:focus-visible")) && /outline:\s*2px solid var\(--accent\)/.test(block.body)),
  "buttons take a 2 px accent focus ring",
);

// Secondary edges use the control border (3:1), not the faint divider.
const secondary = blocks.find((block) => block.selectors.includes("button.secondary"));
assert.ok(secondary && /border-color:\s*var\(--control-border\)/.test(secondary.body), "secondary edges use --control-border");

// The button base sets the medium radius, and nothing later returns buttons to a pill. Only the
// round icon control keeps its own radius.
const radiusBlocks = blocks.filter((block) => block.selectors.includes("button") && /border-radius\s*:/.test(block.body));
const effective = radiusBlocks.at(-1);
assert.ok(effective, "button has a border-radius");
assert.match(effective.body, /border-radius:\s*var\(--radius-md\)/, "the last radius that applies to button is the medium token");
