// The web SOS control (issue 731): one danger button, a confirmation step before
// anything is sent, a way out when there is no GPS fix, and an alert log.
// Structure checks only; the click-through runs in a browser (live checks).
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";

const page = await readFile("web/app/index.html", "utf8");
const app = await readFile("web/app/app.js", "utf8");
const sos = await readFile("web/app/sos.js", "utf8");
const css = await readFile("web/app/app.css", "utf8");

for (const id of [
  "sos-card",
  "sos-start",
  "sos-confirm",
  "sos-confirm-text",
  "sos-send",
  "sos-cancel",
  "sos-manual",
  "sos-lat",
  "sos-lon",
  "sos-status",
  "sos-list",
  "sos-count",
]) {
  assert.ok(page.includes(`id="${id}"`), `missing #${id}`);
}
assert.match(
  page,
  /id="sos-card" data-sections="sharing friends"/,
  "the card shows on the People and Sharing screens",
);
assert.match(page, /id="sos-confirm" class="sos-confirm hidden"/, "confirmation starts hidden");
assert.match(page, /id="sos-manual" class="sos-manual hidden"/, "manual coordinates start hidden");
assert.match(page, /id="sos-start" class="danger sos-button"/);

// The map's SOS button: its accessible name starts with the visible word "SOS" (N1), so a
// voice command or a screen reader names the same control the screen shows.
const mapSosButton = page.match(/<button\b([^>]*\bid="map-sos"[^>]*)>([^<]*)<\/button>/);
assert.ok(mapSosButton, "missing the map SOS button");
const mapSosAria = mapSosButton[1].match(/\baria-label="([^"]*)"/)?.[1] ?? "";
const mapSosShown = mapSosButton[2].trim();
assert.equal(mapSosShown, "SOS", "the map SOS button shows SOS");
assert.ok(
  mapSosAria.startsWith(mapSosShown),
  `the map SOS label "${mapSosAria}" must start with its visible text "${mapSosShown}"`,
);

// The first tap only opens the confirmation; nothing is sent by it.
assert.match(sos, /\$\("sos-start"\)\?\.addEventListener\("click", ask\);/);
const askBody = sos.match(/function ask\(\) \{([\s\S]*?)\n  \}/);
assert.ok(askBody, "missing the SOS ask step");
assert.match(askBody[1], /setConfirming\(true\)/);
assert.doesNotMatch(askBody[1], /api\(|postEmergency|send\(/, "the first tap must not send");
// The map's SOS button asks the same question; it never sends from the map.
const mapSos = app.match(/\$\("map-sos"\)\?\.addEventListener\("click", \(\) => \{([\s\S]*?)\n\}\);/);
assert.ok(mapSos, "missing the map SOS handler");
assert.match(mapSos[1], /sosCard\.ask\(\)/);
assert.doesNotMatch(mapSos[1], /api\(|post/i, "the map button must not send");
assert.match(app, /import \{ createSos \} from "\.\/sos\.js";/);

// The alert is posted from exactly one place, behind the confirm button or the
// coordinates form, to the same endpoint the native client uses.
const postSites = (source) =>
  [...source.matchAll(/"\/api\/v1\/locations\/emergency"/g)].filter((m) =>
    source.slice(m.index, m.index + 80).includes('method: "POST"'),
  ).length;
assert.equal(postSites(sos), 1, "one POST site for the emergency endpoint");
assert.equal(postSites(app), 0, "the app itself never posts an alert");
assert.match(sos, /\$\("sos-send"\)\?\.addEventListener\("click", send\);/);
assert.match(sos, /\$\("sos-manual"\)\?\.addEventListener\("submit", sendManual\);/);
assert.match(sos, /body: \{ latitude: lat, longitude: lon \}/);

// A held Enter key must not carry the first press onto the confirm button.
assert.match(sos, /\$\("sos-confirm-text"\)\?\.focus\(\)/);
// The confirmation gives up by itself and on Escape.
assert.match(sos, /export const SOS_CONFIRM_MS = 15_000;/);
assert.match(sos, /event\.key === "Escape" && !\$\("sos-confirm"\)\.classList\.contains\("hidden"\)/);

// No fix must not leave anyone without a way to raise the alert.
assert.match(sos, /Enter your coordinates to send the alert anyway/);
assert.match(sos, /Math\.abs\(lat\) > 90/);
assert.match(sos, /Math\.abs\(lon\) > 180/);

// Alerts load with the rest of the account data, and sign-out clears the card.
assert.match(app, /api\("\/api\/v1\/locations\/emergency"\)\.catch\(\(\) => \[\]\)/);
assert.match(app, /sosCard\.render\(Array\.isArray\(emergencies\) \? emergencies : \[\]\);/);
const resetStart = app.indexOf("function resetToLogin()");
const resetBody = app.slice(resetStart, app.indexOf("\n}\n", resetStart));
assert.ok(resetStart !== -1, "resetToLogin exists");
assert.ok(resetBody.includes("sosCard.reset();"), "sign-out clears the SOS card");
assert.match(sos, /method: "PATCH",\s*body: \{ resolved \}/);

// Alert text goes in through textContent only.
const render = sos.slice(sos.indexOf("function render(items)"), sos.indexOf("/** Wire the card"));
assert.ok(render.length > 100, "found the alert log renderer");
assert.doesNotMatch(render.replace(/list\.innerHTML = "";|list\.innerHTML = '<li class="muted small">No alerts sent\.<\/li>';/g, ""), /innerHTML/);

assert.match(css, /\.sos-button \{[^}]*width: 100%/);
assert.match(css, /button\.danger \{/);

console.log("PASS  web SOS control: confirm first, manual fallback, alert log");
