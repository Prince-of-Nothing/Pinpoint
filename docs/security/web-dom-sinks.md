# Web client DOM sinks

Status: reviewed 2026-12-07 for SEC-50 (issue #708). This is the finished list of
every place the web client parses markup, which the threat model's F-15 review
had only partly covered.

The check is `web/app/test/dom-sinks.mjs`, run by the `web-tests` job in
`.github/workflows/ci.yml`. It counts the sinks in each file and fails when a
file gains or loses one, so a new sink is reviewed before it lands.

## How each site was classified

- **constant**: the markup is a literal, a fixed list, or `""`. No server or user
  value reaches it.
- **escaped**: interpolated values pass through `escapeHtml()`, or are cast with
  `Number()` first. Option values come from a fixed list, and `checked`/`disabled`
  flags come from booleans.
- **user-controlled, unescaped**: none found.

Every `escapeHtml()` escapes `& < > " '`, so it is safe in element text and in
quoted attributes.

## Inventory

| File | Sites (line) | Result |
|------|--------------|--------|
| `web/app/app.js` | 219, 220, 743, 745, 828, 833, 884, 914, 918, 941, 974, 976, 1302, 1318, 1432, 1434, 2524, 2956, 3085 | constant or `""` |
| `web/app/app.js` | 1104, 1106 | constant |
| `web/app/app.js` | 1111 (sessions list) | escaped: `auth_method`, `id`, `last_activity`; the badge text is a constant |
| `web/app/nav.js` | 140, 156, 157, 268, 409, 435, 563, 592, 593, 603, 604, 656, 958, 1057, 1062, 1063 | constant or `""` |
| `web/app/nav.js` | 673 (route progress) | constant: the labels are `A`, the 1-based stop number and `B` |
| `web/app/sos.js` | 101, 198, 203 | constant or `""` |
| `web/app/admin.js` | 39 | `""` |
| `web/app/admin.js` | 60 | constant (`Loading…`) |
| `web/app/admin.js` | 64 | escaped: `err.message` |
| `web/app/admin/audit.js` | 9, 23 | constant templates |
| `web/app/admin/audit.js` | 30 | escaped: time, `actor_username`, `action`, `target`, `detail` |
| `web/app/admin/diagnostics.js` | 9, 35 | constant templates |
| `web/app/admin/diagnostics.js` | 42 | escaped: `status`, `category`, `reporter`, `platform`, `app_version`, `message`, time; `id` via `Number()` |
| `web/app/admin/overview.js` | 18 | escaped: `version`; counters via `Number()`, labels via `escapeHtml()` |
| `web/app/admin/users.js` | 15 | constant form template |
| `web/app/admin/users.js` | 80 (reset target list) | escaped: `id`, `full_name`, `email` |
| `web/app/admin/users.js` | 97 | constant |
| `web/app/admin/users.js` | 100 (user table) | escaped: `id`, `full_name`, `email`, `auth_method`; role options are a fixed list |

Friend and People rows are built from DOM nodes (`createElement` and
`textContent`), not from markup. A display name such as
`<img src=x onerror=...>` therefore renders as text. `web/app/test/dom-sinks.mjs`
checks this path and the `escapeHtml` output for a hostile name.

## Outside `web/app`

- `src/bin/pinpoint-weba.rs` is the Rust/WASM admin client. Its one `set_html`
  call interpolates the typed email through `escape_html` from
  `src/webapp/validation.rs`.
- `web/weba/pinpoint-weba.js` is generated wasm-bindgen glue. It only forwards the
  Rust call above.
- `web/map/` has no markup sinks.

## Rule for new code

Build markup from DOM nodes and `textContent`. If you must use `innerHTML`, wrap
every value in `escapeHtml()` or use a constant, then update the count in
`web/app/test/dom-sinks.mjs` and the table above in the same commit.
