// Live check for two safety controls:
//   - the recovery code is a centred, blocking dialog: Copy comes first, and
//     "I saved it" stays off until the tick box is checked
//   - the map's SOS control opens the two-step confirm in People and sends nothing
//     until the person confirms
const assert = require("node:assert/strict");
const { chromium } = require("playwright");

const base = process.env.PINPOINT_BASE_URL || "http://127.0.0.1:8080";
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

(async () => {
  const browser = await chromium.launch();
  const context = await browser.newContext({
    viewport: { width: 1440, height: 900 },
    serviceWorkers: "block",
  });
  const page = await context.newPage();

  await page.goto(base, { waitUntil: "networkidle" });
  await page.click("#anonymous");
  await page.waitForSelector("#recovery-panel:not(.hidden)", { timeout: 15000 });

  // The dialog is centred in the viewport.
  const box = await page.evaluate(() => {
    const r = document.getElementById("recovery-panel").getBoundingClientRect();
    return { cx: r.left + r.width / 2, cy: r.top + r.height / 2, vw: innerWidth, vh: innerHeight };
  });
  assert.ok(Math.abs(box.cx - box.vw / 2) < 4 && Math.abs(box.cy - box.vh / 2) < 4, "the recovery dialog is centred");

  // Copy is the first action; "I saved it" waits for the tick box.
  const firstButton = await page.evaluate(() => document.querySelector("#recovery-panel .row button").id);
  assert.equal(firstButton, "recovery-copy", "Copy comes first");
  assert.equal(await page.isDisabled("#recovery-dismiss"), true, "I saved it is off until ticked");
  await page.check("#recovery-ack");
  assert.equal(await page.isDisabled("#recovery-dismiss"), false, "ticking turns I saved it on");
  await page.click("#recovery-dismiss");
  await page.waitForSelector("#recovery-panel", { state: "hidden", timeout: 5000 });

  // The map's SOS opens the confirm step in People, and nothing is sent yet.
  await page.waitForSelector("#map-sos", { state: "visible", timeout: 10000 });
  await page.click("#map-sos");
  await page.waitForSelector("#sos-confirm:not(.hidden)", { timeout: 5000 });
  assert.equal(await page.textContent("#sos-count"), "0 open", "opening the confirm sends no alert");
  assert.equal(await page.textContent("#sos-status"), "", "no status is shown before confirming");
  await page.click("#sos-cancel");
  await page.waitForSelector("#sos-confirm", { state: "hidden", timeout: 5000 });
  assert.equal(await page.textContent("#sos-count"), "0 open", "cancelling sends no alert");

  await browser.close();
  console.log("PASS  recovery dialog is centred and blocking; map SOS opens the two-step confirm and sends nothing");
})().catch((error) => {
  console.error(error);
  process.exit(1);
});
