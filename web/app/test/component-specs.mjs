// Component specs: one page per pattern in design/components, each with the eleven sections the
// design plan names. A spec without them is not a spec.
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";

const PATTERNS = ["button", "surface", "segmented-control", "tab-bar", "chip", "field", "badge", "sheet"];
const SECTIONS = [
  "Name",
  "Purpose",
  "Anatomy",
  "Variants",
  "States",
  "Behaviour",
  "Content",
  "Accessibility",
  "Responsive",
  "Tokens",
  "Related",
];

for (const pattern of PATTERNS) {
  const path = `design/components/${pattern}.md`;
  const text = await readFile(path, "utf8").catch(() => {
    throw new Error(`${path} is missing`);
  });
  for (const section of SECTIONS) {
    assert.match(text, new RegExp(`^## ${section}\s*$`, "m"), `${path} has no "## ${section}" section`);
  }
}
