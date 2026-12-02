// The web SOS control (issue 731): one danger button, a confirmation step before
// anything is sent, a way out when there is no GPS fix, and an alert log.
// Structure checks only; the click-through runs in a browser (live checks).
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";

const page = await readFile("web/app/index.html", "utf8");
const app = await readFile("web/app/app.js", "utf8");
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

// The first tap only opens the confirmation; nothing is sent by it.
const startHandler = app.match(/\$\("sos-start"\)\?\.addEventListener\("click", \(\) => \{([\s\S]*?)\n\}\);/);
assert.ok(startHandler, "missing the SOS start handler");
assert.match(startHandler[1], /setSosConfirming\(true\)/);
assert.doesNotMatch(startHandler[1], /api\(|postEmergency|sendSos/, "the first tap must not send");

// The alert is posted from exactly one place, behind the confirm button or the
// coordinates form, to the same endpoint the native client uses.
assert.equal(
  [...app.matchAll(/"\/api\/v1\/locations\/emergency"/g)].filter((m) =>
    app.slice(m.index, m.index + 80).includes("POST") || app.slice(m.index, m.index + 80).includes("method: \"POST\""),
  ).length,
  1,
  "one POST site for the emergency endpoint",
);
assert.match(app, /\$\("sos-send"\)\?\.addEventListener\("click", sendSos\);/);
assert.match(app, /\$\("sos-manual"\)\?\.addEventListener\("submit", sendSosManual\);/);
assert.match(app, /body: \{ latitude: lat, longitude: lon \}/);

// A held Enter key must not carry the first press onto the confirm button.
assert.match(app, /\$\("sos-confirm-text"\)\?\.focus\(\)/);
// The confirmation gives up by itself and on Escape.
assert.match(app, /const SOS_CONFIRM_MS = 15_000;/);
assert.match(app, /event\.key === "Escape" && !\$\("sos-confirm"\)\.classList\.contains\("hidden"\)/);

// No fix must not leave anyone without a way to raise the alert.
assert.match(app, /Enter your coordinates to send the alert anyway/);
assert.match(app, /Math\.abs\(lat\) > 90/);
assert.match(app, /Math\.abs\(lon\) > 180/);

// Alerts load with the rest of the account data, and sign-out clears the card.
assert.match(app, /api\("\/api\/v1\/locations\/emergency"\)\.catch\(\(\) => \[\]\)/);
assert.match(app, /renderEmergencies\(Array\.isArray\(emergencies\) \? emergencies : \[\]\);/);
const resetStart = app.indexOf("function resetToLogin()");
const resetBody = app.slice(resetStart, app.indexOf("\n}\n", resetStart));
assert.ok(resetStart !== -1, "resetToLogin exists");
assert.ok(resetBody.includes("resetSos();"), "sign-out clears the SOS card");
assert.match(app, /method: "PATCH",\s*body: \{ resolved \}/);

// Alert text goes in through textContent only.
const render = app.slice(app.indexOf("function renderEmergencies"), app.indexOf("async function setEmergencyResolved"));
assert.doesNotMatch(render.replace(/list\.innerHTML = "";|list\.innerHTML = '<li class="muted small">No alerts sent\.<\/li>';/g, ""), /innerHTML/);

assert.match(css, /\.sos-button \{[^}]*width: 100%/);
assert.match(css, /button\.danger \{/);

console.log("PASS  web SOS control: confirm first, manual fallback, alert log");
