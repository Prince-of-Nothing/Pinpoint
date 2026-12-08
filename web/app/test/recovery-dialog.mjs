// The recovery-code dialog, run against fake elements: no browser. The browser suites
// (live-safety-controls, live-recover-account) check it on the real page.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createRecoveryDialog } from "../recovery.js";

function fakeElement() {
  const listeners = new Map();
  return {
    textContent: "",
    checked: false,
    disabled: false,
    visible: false,
    focusOptions: null,
    focus(options) {
      this.focusOptions = options;
    },
    addEventListener(type, handler) {
      listeners.set(type, [...(listeners.get(type) || []), handler]);
    },
    async fire(type) {
      for (const handler of listeners.get(type) || []) await handler({});
    },
  };
}

function setup(clipboard) {
  const ids = ["recovery-panel", "recovery-code", "recovery-ack", "recovery-dismiss", "recovery-copy"];
  const el = Object.fromEntries(ids.map((id) => [id, fakeElement()]));
  const statuses = [];
  const dialog = createRecoveryDialog({
    $: (id) => el[id],
    show: (node, visible) => {
      node.visible = visible;
    },
    setStatus: (text, isError = false) => statuses.push({ text, isError }),
    clipboard,
  });
  dialog.bind();
  return { dialog, el, statuses };
}

// Opening shows the code and blocks dismissal until it is acknowledged.
{
  const t = setup({ writeText: async () => {} });
  t.el["recovery-ack"].checked = true; // left over from a previous code
  t.dialog.open("ABCD-EFGH");
  assert.equal(t.el["recovery-panel"].visible, true);
  assert.equal(t.el["recovery-code"].textContent, "ABCD-EFGH");
  assert.equal(t.el["recovery-ack"].checked, false, "the tick is cleared for each new code");
  assert.equal(t.el["recovery-dismiss"].disabled, true, "I saved it starts off");
  assert.deepEqual(t.el["recovery-copy"].focusOptions, { preventScroll: true }, "Copy takes focus without scrolling");

  t.el["recovery-ack"].checked = true;
  await t.el["recovery-ack"].fire("change");
  assert.equal(t.el["recovery-dismiss"].disabled, false, "ticking turns I saved it on");
  t.el["recovery-ack"].checked = false;
  await t.el["recovery-ack"].fire("change");
  assert.equal(t.el["recovery-dismiss"].disabled, true, "unticking turns it off again");
}

// Dismissing hides the dialog and forgets the code.
{
  const t = setup({ writeText: async () => {} });
  t.dialog.open("ABCD-EFGH");
  await t.el["recovery-dismiss"].fire("click");
  assert.equal(t.el["recovery-panel"].visible, false);
  assert.equal(t.el["recovery-code"].textContent, "", "the code is not left in the page");
}

// Copy writes the code to the clipboard and says so.
{
  let written = null;
  const t = setup({
    writeText: async (text) => {
      written = text;
    },
  });
  t.dialog.open("ABCD-EFGH");
  await t.el["recovery-copy"].fire("click");
  assert.equal(written, "ABCD-EFGH");
  assert.deepEqual(t.statuses.at(-1), { text: "Recovery code copied.", isError: false });
}

// A refused or missing clipboard falls back to a message, never an exception.
for (const clipboard of [
  {
    writeText: async () => {
      throw new Error("denied");
    },
  },
  undefined,
]) {
  const t = setup(clipboard);
  t.dialog.open("ABCD-EFGH");
  await t.el["recovery-copy"].fire("click");
  assert.deepEqual(t.statuses.at(-1), { text: "Select the code and copy it manually.", isError: true });
}

// The app uses the module for every place that opened or closed the dialog by hand.
{
  const app = readFileSync(new URL("../app.js", import.meta.url), "utf8");
  assert.match(app, /import \{ createRecoveryDialog \} from "\.\/recovery\.js";/);
  assert.equal((app.match(/recoveryDialog\.open\(body\.recovery_code\)/g) || []).length, 2, "both sign-up paths open it");
  assert.match(app, /recoveryDialog\.close\(\);/, "sign-out closes it");
  assert.match(app, /recoveryDialog\.bind\(\);/);
  assert.equal(/\$\("recovery-[a-z]+"\)/.test(app), false, "app.js no longer touches the dialog's elements");
}

console.log("PASS  recovery dialog: blocking until acknowledged, copy with fallback, code forgotten on close");
