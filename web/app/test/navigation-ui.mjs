// The tab bar must switch real screens instead of scrolling one long drawer,
// and the map must expose its basemap and layer controls.
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import path from "node:path";
import { pathToFileURL } from "node:url";

const page = await readFile("web/app/index.html", "utf8");
const app = await readFile("web/app/app.js", "utf8");
const css = await readFile("web/app/app.css", "utf8");
const map = await readFile("web/app/map.js", "utf8");
const { lineLengthMeters } = await import(
  pathToFileURL(path.resolve("web/app/measure.js")).href
);

const screens = ["friends", "sharing", "today", "chats", "account"];

// Four tabs: Map, People (Friends + Sharing), Today, Chats. Account lives in
// the avatar menu; the Sharing and Account screens stay reachable by name.
const tabs = [...page.matchAll(/data-tab="([a-z]+)"/g)].map((m) => m[1]);
assert.deepEqual(
  [...new Set(tabs)].sort(),
  ["chats", "friends", "map", "today"],
  "the tab bar must offer Map, People, Today and Chats",
);
assert.match(page, /data-tab="friends">[\s\S]*?<span id="friends-label">People<\/span>\s*<\/button>/, "the friends tab is labelled People");
assert.match(page, /<button type="button" id="place-edit-osm" class="secondary">Edit in OpenStreetMap<\/button>/, "a place offers Edit in OpenStreetMap");
{
  const navSource = await readFile(path.resolve("web/app/nav.js"), "utf8");
  assert.match(navSource, /\$\("place-edit-osm"\)\.addEventListener\("click", \(\) => \{\s*const url = selected \? osmEditUrl\(/, "the edit link opens the OSM editor for the selected place");
}
assert.match(app, /friends: \{ eyebrow: "People", title: "People" \}/);
for (const id of ["publish-card", "shares-card"]) {
  const card = page.match(new RegExp(`<div class="card[^"]*"(?: id="${id}")?[^>]*data-sections="([^"]+)"[^>]*>`, "g")) || [];
  assert.ok(card.some((tag) => tag.includes(id) && /data-sections="sharing friends"/.test(tag)), `${id} must show on People`);
}
assert.match(app, /setScreen\("account"\);\s*setDrawer\(true, false\);\s*\$\("account-card"\)/, "a forced password change opens the Account screen");
// People: what is live now, what you share, then people, then the rest. DOM order
// is the on-screen order, so Tab follows what the person sees.
const peopleOrder = ['id="live-now-card"', 'class="card publish-card"', 'id="friends-card"', 'id="shares-card"'].map((m) =>
  page.indexOf(m),
);
assert.ok(peopleOrder.every((i) => i > 0), "missing a People card");
assert.deepEqual([...peopleOrder].sort((a, b) => a - b), peopleOrder, "People cards must be in reading order in the DOM");
assert.doesNotMatch(css, /\.drawer\[data-screen="friends"\][^{]*\{ order:/, "no CSS reordering of People cards");

assert.match(page, /id="social-drawer"[^>]*data-screen="friends"/);
const sections = [...page.matchAll(/data-sections="([^"]+)"/g)].map((m) => m[1]);
for (const name of screens) {
  // data-sections is a space-separated list, matched in CSS with ~=.
  assert.ok(
    sections.some((list) => list.split(/\s+/).includes(name)),
    `no card is assigned to ${name}`,
  );
  assert.ok(
    css.includes(
      `.drawer[data-screen="${name}"] .card:not([data-sections~="${name}"])`,
    ),
    `missing the ${name} screen rule in app.css`,
  );
  assert.match(
    app,
    new RegExp(`${name}: \\{ eyebrow:`),
    `no screen title for ${name}`,
  );
}

assert.match(app, /function setScreen\(name\)/);
assert.match(app, /drawer\.dataset\.screen = name/);

for (const id of [
  "map-layers-toggle",
  "map-controls",
  "basemap-offline",
  "basemap-streets",
  "layer-friends",
  "layer-trail",
  "layer-notes",
]) {
  assert.ok(page.includes(`id="${id}"`), `missing #${id}`);
}

assert.match(app, /state\.layers\.friends \? state\.locations : \[\]/);
assert.match(app, /state\.layers\.notes \? state\.notes : \[\]/);
for (const kind of ["offline", "streets", "satellite"]) {
  assert.match(app, new RegExp(`chooseBasemap\\("${kind}"\\)`), `no ${kind} map type`);
}
assert.match(
  app,
  /if \(!event\.target\.checked && mapApi\?\.getLayers\?\.\(\)\.satellite\)/,
  "turning the online map off must drop satellite imagery too",
);
assert.match(app, /setTrail\(event\.target\.checked\)/);
assert.match(app, /pinpoint:theme/);
assert.match(
  app,
  /const theme = document\.documentElement\.dataset\.theme/,
  "the map must start with the saved theme",
);

// Desktop: the section cards are a right column, not a bottom sheet, and the
// map chrome must not sit under them.
assert.match(css, /@media \(min-width: 981px\)/);
assert.match(
  css,
  /body:has\(\.drawer\.open\) \.app-shell \.map \{/,
  "the open drawer must shrink the map instead of overlaying it",
);
assert.match(
  css,
  /\.app-shell \.maplibregl-ctrl-bottom-right/,
  "map controls need a mobile offset above the search and tab bars",
);
assert.match(
  app,
  /matchMedia\?\.\("\(min-width: 981px\)"\)/,
  "desktop sign-in must open the section column",
);

// Narrow windows and phones: search sits at the top edge (as on desktop),
// and its results, chips and the layers menu open below it, not upwards.
const topSearchStart = css.indexOf("Search at the top on every width");
assert.ok(topSearchStart > 0, "missing the top-search block");
const topSearch = css.slice(topSearchStart);
assert.match(topSearch, /@media \(max-width: 980px\)/);
assert.match(
  topSearch,
  /\.map-topbar \{\s*top: calc\(0\.75rem \+ var\(--safe-top\)\);\s*bottom: auto;/,
  "the narrow search bar must be top-anchored",
);
assert.match(
  topSearch,
  /\.search-results,\s*\.category-chips,\s*\.map-controls \{\s*top: calc\(4\.6rem \+ var\(--safe-top\)\);\s*bottom: auto;/,
  "results, chips and the layers menu must open under the search bar",
);
assert.match(
  topSearch,
  /\.nav-banner \{ top: calc\(4\.6rem \+ var\(--safe-top\)\); \}/,
  "the navigation banner must not cover the search bar",
);
assert.match(css, /^#user-email \{ display: none; \}/m, "the header must not show the account email");

// The drawer itself must move from the bottom sheet to the right column at the
// same breakpoint, not just the map.
const wideCssStart = css.indexOf("@media (min-width: 981px)");
assert.ok(wideCssStart > 0, "missing the 981 px desktop breakpoint");
const mobileDrawer =
  css.slice(0, wideCssStart).match(/\.drawer \{[^}]*\}/s)?.[0] ?? "";
const wideDrawer =
  css.slice(wideCssStart).match(/\.drawer \{[^}]*\}/s)?.[0] ?? "";
assert.match(
  mobileDrawer,
  /bottom: calc\(4\.6rem \+ var\(--safe-bottom\)\);/,
  "the narrow drawer must stay bottom-anchored",
);
assert.match(wideDrawer, /left: 0;/, "the wide drawer must pin to the left edge");
assert.match(wideDrawer, /right: auto;/, "the wide drawer must leave the right edge");
assert.match(wideDrawer, /width: 380px;/, "the wide drawer must be a 380 px column");
assert.match(
  wideDrawer,
  /border-right: 1px solid var\(--border\);/,
  "the wide drawer must draw a column divider on its inner edge",
);
assert.doesNotMatch(
  wideDrawer,
  /bottom: calc\(4\.6rem/,
  "the wide drawer must not keep the bottom-sheet anchor",
);
// Overlays centred on the map must centre on the part the column leaves
// visible, and the navigation banner must not cover the top search bar.
const wideCss = css.slice(wideCssStart);
assert.match(
  wideCss,
  /body:has\(\.drawer\.open\) \.map-empty-state \{ left: 380px; \}/,
  "the empty-map card must stay clear of the open column on its left",
);
for (const overlay of ["\\.nav-banner", "#status"]) {
  const rule =
    wideCss.match(new RegExp(`body:has\\(\\.drawer\\.open\\) ${overlay} \\{[^}]*\\}`, "s"))?.[0] ?? "";
  assert.match(
    rule,
    /left: calc\(380px \+ \(100% - 380px\) \/ 2\);/,
    `${overlay} must centre on the visible map while the column is open`,
  );
  assert.match(rule, /380px - 2rem/, `${overlay} must not reach under the column`);
}
assert.match(
  wideCss,
  /\.nav-banner \{ top: 4\.6rem; \}/,
  "the desktop navigation banner must sit below the top search bar",
);
// Command bar: one row at the top; the header only shows on the sign-in screen,
// and account, theme and sign-out live in the avatar menu at the end of the bar.
assert.match(css, /body:has\(#app-panel:not\(\.hidden\)\) > header \{ display: none; \}/);
const topbarHtml = page.slice(page.indexOf('<div class="map-topbar">'), page.indexOf('<div id="map-controls"'));
for (const id of ["session-bar", "account-avatar", "user-handle", "account-open", "theme-toggle", "logout", "admin-tab"]) {
  assert.ok(topbarHtml.includes(`id="${id}"`), `#${id} must be in the command bar's account menu`);
}
assert.ok(!page.slice(0, page.indexOf("<main")).includes('id="logout"'), "the header must not hold session controls");
assert.match(app, /\$\("account-open"\)\?\.addEventListener\("click", \(\) => \{\s*setScreen\("account"\);\s*setDrawer\(true\);/);
assert.match(app, /event\.key === "Escape" && accountMenu\?\.open/);
assert.match(
  css,
  /@media \(max-width: 600px\) \{[^}]*\}\s*\.map-topbar #drawer-toggle \{ display: none; \}|@media \(max-width: 600px\) \{\s*\.map-topbar \{ gap: 0\.35rem; \}\s*\.map-topbar #drawer-toggle \{ display: none; \}/,
  "phones drop the panels button (the tab bar opens panels) so search stays readable",
);
assert.match(
  app,
  /if \(event\.key !== "Escape" \|\| event\.defaultPrevented\) return;\s*\/\/ The admin overlay owns Escape/,
  "the drawer must not close on an Escape another surface already handled",
);
assert.match(map, /showCompass: true/);
assert.match(map, /visualizePitch: true/);
assert.match(map, /new maplibregl\.FullscreenControl\(\)/);

// Map actions and the measure tool.
for (const id of ["map-menu", "measure-hud", "measure-text", "measure-undo", "measure-clear"]) {
  assert.ok(page.includes(`id="${id}"`), `missing #${id}`);
}
for (const action of ["from", "to", "measure", "note", "copy"]) {
  assert.ok(
    page.includes(`data-map-action="${action}"`),
    `missing map action ${action}`,
  );
}
assert.match(app, /onContextMenu: \(point\) => showMapMenu\(point\)/);
assert.match(app, /function startMeasure\(point\)/);
assert.match(app, /mapApi\?\.setMeasurePoints\(measurePoints\)/);
assert.match(map, /container\.addEventListener\("contextmenu", handleContextMenu\)/);
assert.match(map, /function setMeasurePoints\(points\)/);
assert.match(map, /id: MEASURE_LAYER/);
assert.match(map, /function applyFriendLabels/);
assert.match(map, /element\.className = "friend-label"/);
assert.match(css, /\.friend-label \{/);

const oneSegment = lineLengthMeters([[0, 0], [0, 0.001]]);
assert.ok(oneSegment > 100 && oneSegment < 115, `one segment was ${oneSegment} m`);
const twoSegments = lineLengthMeters([[0, 0], [0, 0.001], [0, 0.002]]);
assert.ok(Math.abs(twoSegments - oneSegment * 2) < 1e-6);
assert.equal(lineLengthMeters([]), 0);
assert.equal(lineLengthMeters([["bad", 0]]), 0);

// Location: a plain-HTTP origin gets a clear message, a refused permission has its own,
// and the follow button is a toggle with aria-pressed (docs/goals/maps.md A3, A4, A2).
assert.match(map, /Location needs a secure connection/, "insecure origins get a clear location message (A3)");
assert.match(map, /Location is blocked for this site/, "a refused permission gets its own message (A4)");
assert.match(page, /id="locate-button"[^>]*aria-pressed="false"/, "the locate button is a toggle (A2)");

// Named regions (N2). MapLibre gives its own canvas role=region and the name "Map", inside
// #map, so #map must not get a second region with that name (a duplicate landmark). The
// route progress panel is a named region of its own. It is not aria-live: it updates on
// every GPS fix.
const maplibre = await readFile("web/vendor/maplibre-gl.js", "utf8");
assert.match(page, /<div id="map" class="map" aria-label="Map"><\/div>/, "the map keeps its name");
assert.doesNotMatch(page, /<div id="map"[^>]*\brole=/, "the map wrapper adds no second region");
assert.match(maplibre, /setAttribute\(`role`,`region`\)/, "MapLibre labels its canvas as a region");
assert.match(
  page,
  /<div id="route-progress" class="route-progress hidden" role="region" aria-label="Route progress"><\/div>/,
  "the route progress panel is a named region",
);
assert.doesNotMatch(page, /<div id="route-progress"[^>]*aria-live/, "route progress is not live");

console.log("PASS  tabs switch real screens and the map exposes basemap and layer controls");
