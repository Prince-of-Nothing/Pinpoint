// Live check for the SOS path from the map: the control opens the two-step
// confirm, and only the confirm sends an alert that appears in the open list.
const assert = require("node:assert/strict");
const { chromium } = require("playwright");

const base = process.env.PINPOINT_BASE_URL || "http://127.0.0.1:8080";
const HOME = { latitude: 47.0105, longitude: 28.8638 };
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

(async () => {
  const browser = await chromium.launch();
  const context = await browser.newContext({
    viewport: { width: 1440, height: 900 },
    serviceWorkers: "block",
    permissions: ["geolocation"],
    geolocation: HOME,
  });
  const page = await context.newPage();

  await page.goto(base, { waitUntil: "networkidle" });
  await page.click("#anonymous");
  await page.waitForSelector("#recovery-panel:not(.hidden)", { timeout: 15000 });
  await page.check("#recovery-ack");
  await page.click("#recovery-dismiss");
  await page.waitForSelector("#app-panel:not(.hidden)", { timeout: 15000 });
  await sleep(600);

  assert.equal(await page.textContent("#sos-count"), "0 open", "no alert is open at the start");
  await page.click("#map-sos");
  await page.waitForSelector("#sos-confirm:not(.hidden)", { timeout: 5000 });
  assert.equal(await page.textContent("#sos-count"), "0 open", "the first tap sends nothing");

  await page.click("#sos-send");
  await page.waitForFunction(
    () => document.getElementById("sos-count")?.textContent.trim() === "1 open",
    null,
    { timeout: 15000 },
  );
  assert.equal(await page.textContent("#sos-count"), "1 open", "the confirmed alert is open");
  assert.ok(await page.isHidden("#sos-confirm"), "the confirm step closes after sending");

  await browser.close();
  console.log("PASS  the map SOS sends only after its confirm, and the alert appears as open");
})().catch((error) => {
  console.error(error);
  process.exit(1);
});
