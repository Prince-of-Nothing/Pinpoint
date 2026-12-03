// The SOS flow itself, run against fake elements and a fake API: no browser. The
// structure of the page and the wiring are checked in sos-ui.mjs; this checks what the
// card does when it is used.
import assert from "node:assert/strict";
import { createSos, SOS_CONFIRM_MS } from "../sos.js";

function fakeElement() {
  const classes = new Set();
  const listeners = new Map();
  return {
    textContent: "",
    value: "",
    disabled: false,
    innerHTML: "",
    className: "",
    type: "",
    attributes: {},
    focused: 0,
    resetCalls: 0,
    children: [],
    classList: {
      toggle: (name, on) => (on ? classes.add(name) : classes.delete(name)),
      contains: (name) => classes.has(name),
    },
    setAttribute(name, value) {
      this.attributes[name] = value;
    },
    focus() {
      this.focused += 1;
    },
    reset() {
      this.resetCalls += 1;
    },
    append(...nodes) {
      this.children.push(...nodes);
    },
    appendChild(node) {
      this.children.push(node);
    },
    addEventListener(type, handler) {
      listeners.set(type, [...(listeners.get(type) || []), handler]);
    },
    async fire(type, event = { preventDefault() {}, key: "" }) {
      for (const handler of listeners.get(type) || []) await handler(event);
    },
  };
}

const IDS = [
  "sos-card",
  "sos-start",
  "sos-confirm",
  "sos-confirm-text",
  "sos-send",
  "sos-cancel",
  "sos-manual",
  "sos-manual-cancel",
  "sos-lat",
  "sos-lon",
  "sos-status",
  "sos-list",
  "sos-count",
];

function setup({ locate, api } = {}) {
  const elements = Object.fromEntries(IDS.map((id) => [id, fakeElement()]));
  elements["sos-confirm"].classList.toggle("hidden", true);
  const calls = [];
  const statuses = [];
  let refreshes = 0;
  let scheduled = null;
  const sos = createSos({
    $: (id) => elements[id] || null,
    show: (el, visible) => el.classList.toggle("hidden", !visible),
    api:
      api ||
      (async (path, options) => {
        calls.push({ path, ...options });
        return {};
      }),
    setStatus: (text, isError = false) => statuses.push({ text, isError }),
    refresh: async () => {
      refreshes += 1;
    },
    fmtTime: (iso) => `at ${iso}`,
    locate: locate || (async () => ({ lat: 47.01, lon: 28.86 })),
    createElement: fakeElement,
    timers: {
      setTimeout: (fn, ms) => {
        scheduled = { fn, ms };
        return 1;
      },
      clearTimeout: () => {
        scheduled = null;
      },
    },
  });
  sos.bind();
  return {
    sos,
    elements,
    calls,
    statuses,
    refreshes: () => refreshes,
    scheduled: () => scheduled,
  };
}

const hidden = (el) => el.classList.contains("hidden");

// The first tap only asks; nothing is sent.
{
  const t = setup();
  await t.elements["sos-start"].fire("click");
  assert.equal(hidden(t.elements["sos-confirm"]), false, "the question is shown");
  assert.equal(hidden(t.elements["sos-start"]), true, "the start button steps aside");
  assert.equal(t.elements["sos-start"].attributes["aria-expanded"], "true");
  assert.equal(t.elements["sos-confirm-text"].focused, 1, "focus lands on the question, not a button");
  assert.equal(t.calls.length, 0, "the first tap sends nothing");
  assert.equal(t.scheduled().ms, SOS_CONFIRM_MS, "the question gives up on its own");

  // It gives up after the timeout and hands focus back to the start button.
  t.scheduled().fn();
  assert.equal(hidden(t.elements["sos-confirm"]), true);
  assert.equal(hidden(t.elements["sos-start"]), false);
  assert.equal(t.elements["sos-start"].focused, 1);
  assert.equal(t.calls.length, 0);
}

// Cancel and Escape close the question without sending.
{
  const t = setup();
  t.sos.ask();
  await t.elements["sos-cancel"].fire("click");
  assert.equal(hidden(t.elements["sos-confirm"]), true);
  t.sos.ask();
  let prevented = false;
  await t.elements["sos-card"].fire("keydown", { key: "Escape", preventDefault: () => (prevented = true) });
  assert.equal(prevented, true);
  assert.equal(hidden(t.elements["sos-confirm"]), true);
  assert.equal(t.calls.length, 0);
}

// Confirming sends one alert with the fix, reports it, and refreshes the account data.
{
  const t = setup();
  t.sos.ask();
  await t.elements["sos-send"].fire("click");
  assert.equal(t.calls.length, 1);
  assert.deepEqual(t.calls[0], {
    path: "/api/v1/locations/emergency",
    method: "POST",
    body: { latitude: 47.01, longitude: 28.86 },
  });
  assert.match(t.elements["sos-status"].textContent, /^Emergency alert sent at /);
  assert.equal(t.elements["sos-status"].classList.contains("error"), false);
  assert.equal(t.statuses.at(-1).text, "Emergency alert sent.");
  assert.equal(t.refreshes(), 1);
  assert.equal(t.elements["sos-send"].disabled, false, "the button is usable again");
  assert.equal(hidden(t.elements["sos-confirm"]), true);
}

// A second press while the first is in flight does not send a second alert.
{
  let release;
  const gate = new Promise((resolve) => (release = resolve));
  const t = setup({ locate: () => gate });
  t.sos.ask();
  const first = t.elements["sos-send"].fire("click");
  const second = t.elements["sos-send"].fire("click");
  assert.equal(t.elements["sos-send"].disabled, true, "disabled while finding the location");
  release({ lat: 1, lon: 2 });
  await Promise.all([first, second]);
  assert.equal(t.calls.length, 1, "one alert, not two");
}

// No fix: nobody is left without a way to raise the alert.
{
  const t = setup({
    locate: async () => {
      throw new Error("Location permission is blocked for this site.");
    },
  });
  t.sos.ask();
  await t.elements["sos-send"].fire("click");
  assert.equal(t.calls.length, 0);
  assert.match(t.elements["sos-status"].textContent, /Enter your coordinates to send the alert anyway\.$/);
  assert.equal(t.elements["sos-status"].classList.contains("error"), true);
  assert.equal(hidden(t.elements["sos-manual"]), false, "the coordinates form opens");
  assert.equal(t.elements["sos-lat"].focused, 1);
  assert.equal(t.elements["sos-send"].disabled, false);
}

// Coordinates that are empty, not numbers or out of range are refused before anything is sent.
for (const [lat, lon] of [
  ["", ""],
  ["47", ""],
  ["abc", "28"],
  ["91", "28"],
  ["47", "181"],
  ["-90.5", "0"],
]) {
  const t = setup();
  t.elements["sos-lat"].value = lat;
  t.elements["sos-lon"].value = lon;
  await t.elements["sos-manual"].fire("submit");
  assert.equal(t.calls.length, 0, `refused: ${lat || "(empty)"}, ${lon || "(empty)"}`);
  assert.match(t.elements["sos-status"].textContent, /^Enter a latitude from -90 to 90/);
}

// Valid coordinates are sent as numbers and close the form.
{
  const t = setup();
  t.elements["sos-manual"].classList.toggle("hidden", false);
  t.elements["sos-lat"].value = "46.5";
  t.elements["sos-lon"].value = "-28.25";
  await t.elements["sos-manual"].fire("submit");
  assert.deepEqual(t.calls[0].body, { latitude: 46.5, longitude: -28.25 });
  assert.equal(hidden(t.elements["sos-manual"]), true);
}

// A failed send says so, tells the app's status line, and can be tried again.
{
  let fail = true;
  const t = setup({
    api: async (path, options) => {
      if (fail) throw new Error("Network down");
      t.calls.push({ path, ...options });
    },
  });
  t.sos.ask();
  await t.elements["sos-send"].fire("click");
  assert.equal(t.elements["sos-status"].textContent, "The alert was not sent: Network down");
  assert.equal(t.elements["sos-status"].classList.contains("error"), true);
  assert.deepEqual(t.statuses.at(-1), { text: "Network down", isError: true });
  fail = false;
  t.sos.ask();
  await t.elements["sos-send"].fire("click");
  assert.equal(t.calls.length, 1, "the retry went through");
}

// The alert log: counts open alerts, labels each one, and resolves through the API.
{
  const t = setup();
  t.sos.render([
    { id: 7, resolved: false, created_at: "T1", latitude: 47.01234, longitude: 28.86 },
    { id: 6, resolved: true, created_at: "T0", latitude: 1, longitude: 2 },
  ]);
  assert.equal(t.elements["sos-count"].textContent, "1 open");
  const [open, resolved] = t.elements["sos-list"].children;
  assert.equal(open.className, "sos-open");
  assert.equal(resolved.className, "sos-resolved");
  const [text, toggle] = open.children;
  assert.equal(toggle.textContent, "Mark resolved");
  assert.equal(text.children[0].textContent, "Open");
  assert.equal(text.children[1].textContent, "at T1 · 47.0123, 28.8600");
  assert.equal(resolved.children[1].textContent, "Reopen");
  await toggle.fire("click");
  assert.deepEqual(t.calls.at(-1), {
    path: "/api/v1/locations/emergency/7",
    method: "PATCH",
    body: { resolved: true },
  });
  assert.equal(t.refreshes(), 1);

  t.sos.render([]);
  assert.equal(t.elements["sos-count"].textContent, "0 open");
  assert.match(t.elements["sos-list"].innerHTML, /No alerts sent\./);
}

// Sign-out puts the card back to idle.
{
  const t = setup();
  t.sos.ask();
  t.elements["sos-status"].textContent = "left over";
  t.elements["sos-list"].innerHTML = "<li>old</li>";
  t.sos.reset();
  assert.equal(hidden(t.elements["sos-confirm"]), true);
  assert.equal(hidden(t.elements["sos-manual"]), true);
  assert.equal(t.elements["sos-status"].textContent, "");
  assert.equal(t.elements["sos-list"].innerHTML, "");
  assert.equal(t.elements["sos-count"].textContent, "0 open");
  assert.equal(t.elements["sos-manual"].resetCalls, 1);
  assert.equal(t.scheduled(), null, "the confirmation timer is cancelled");
}

console.log("PASS  web SOS flow: ask, cancel, send once, no-fix fallback, validation, retry, alert log, reset");
