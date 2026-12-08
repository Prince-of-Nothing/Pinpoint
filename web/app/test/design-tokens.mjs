// Design tokens: the committed tokens.css and tokens.rs are exactly what the
// generator writes from design/tokens.json, the resolved colours still match the
// baseline both clients were built from (commit 3b5fcc8), and app.css no longer
// declares a palette of its own.
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { render } from "../../../tools/design-tokens/generate.mjs";

const { css, rust, resolved } = render();

// Git may check the files out with CRLF on Windows; compare line endings, not bytes.
const lf = (text) => text.replace(/\r\n/g, "\n");

assert.equal(
  lf(await readFile("web/app/tokens.css", "utf8")),
  css,
  "web/app/tokens.css is stale: run node tools/design-tokens/generate.mjs",
);
assert.equal(
  lf(await readFile("src/ui/tokens.rs", "utf8")),
  rust,
  "src/ui/tokens.rs is stale: run node tools/design-tokens/generate.mjs",
);

// Values at commit 3b5fcc8: src/ui/theme.rs DARK and LIGHT, and app.css :root and
// [data-theme="dark"]. A change here is a design decision, not a refactor.
const BASELINE = {
  light: {
    bg: "#e9ece6",
    panel: "#f8faf6",
    "panel-2": "#eef1eb",
    border: "#d3dacf",
    "control-border": "#6f8276",
    text: "#16261d",
    muted: "#55685c",
    accent: "#18382a",
    "accent-ink": "#f8faf6",
    live: "#f4c21b",
    "live-ink": "#18382a",
    danger: "#b42318",
  },
  dark: {
    bg: "#0e1f17",
    panel: "#15291f",
    "panel-2": "#1b3327",
    border: "#2a4334",
    "control-border": "#6e8c7a",
    text: "#e6eee6",
    muted: "#9fb2a5",
    accent: "#a7d8b6",
    "accent-ink": "#0e1f17",
    live: "#f4c21b",
    "live-ink": "#18382a",
    danger: "#f0857a",
  },
};

for (const theme of ["light", "dark"]) {
  for (const [role, value] of Object.entries(BASELINE[theme])) {
    assert.equal(
      resolved[theme][role]?.toLowerCase(),
      value,
      `${theme} ${role} differs from the 3b5fcc8 baseline`,
    );
  }
}

// Every custom property name the stylesheet used before stays defined, as an alias.
const ALIASES = [
  "bg",
  "panel",
  "panel-2",
  "border",
  "control-border",
  "text",
  "muted",
  "accent",
  "accent-ink",
  "live",
  "live-ink",
  "danger",
  "glass",
  "glass-strong",
  "shadow",
  "radius-sheet",
  "pin-friend",
  "pin-self",
];
for (const name of ALIASES) {
  assert.match(css, new RegExp(`--${name}:`), `tokens.css must define --${name}`);
}

const app = lf(await readFile("web/app/app.css", "utf8"));
const declaresAlias = new RegExp(`^\\s*--(${ALIASES.join("|")})\\s*:`, "m");
assert.ok(
  !declaresAlias.test(app),
  "app.css must not declare palette names; tokens.css owns them",
);

const page = lf(await readFile("web/app/index.html", "utf8"));
assert.ok(
  page.indexOf('href="/tokens.css"') > -1 &&
    page.indexOf('href="/tokens.css"') < page.indexOf('href="/app.css"'),
  "index.html must link /tokens.css before /app.css",
);

const theme = lf(await readFile("src/ui/theme.rs", "utf8"));
assert.ok(!/include_str!\([^)]*app\.css/.test(theme), "theme.rs must not mirror app.css");
