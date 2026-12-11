// Live check for the first-run card and saved places:
//   - a new account sees the welcome card in place of the empty map prompt
//   - a saved place lists under its category heading, with a "Leave now" action
// The reverse-geocode proxy is stubbed, so the check needs no tiles or geocoder.
const assert = require("node:assert/strict");
const { chromium } = require("playwright");

const base = process.env.PINPOINT_BASE_URL || "http://127.0.0.1:8080";
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

(async () => {
  const browser = await chromium.launch();
  const context = await browser.newContext({
    viewport: { width: 1280, height: 720 },
    serviceWorkers: "block",
  });
  const page = await context.newPage();

  await page.route("**/map/reverse*", (route) =>
    route.fulfill({
      status: 200,
      contentType: "application/json",
      body: JSON.stringify({
        short_name: "Test place",
        display_name: "Test place, Chișinău",
        latitude: 47.01,
        longitude: 28.86,
        distance_m: 120,
      }),
    }),
  );

  await page.goto(base, { waitUntil: "networkidle" });
  await page.click("#register-toggle");
  await page.fill("#register-email", `live-saved-${Date.now()}@example.invalid`);
  await page.fill("#register-name", "Live Saved");
  await page.fill("#register-password", "Live-Saved-2026!");
  await page.click('#register-form button[type="submit"]');
  await page.waitForSelector("#app-panel:not(.hidden)", { timeout: 15000 });

  // First run: the welcome card replaces the empty map prompt.
  await page.waitForSelector("#map-empty-state:not(.hidden)", { timeout: 8000 });
  assert.equal(
    (await page.textContent("#map-empty-state h2")).trim(),
    "Welcome to Pinpoint",
    "the first-run card welcomes the person",
  );
  assert.match(
    (await page.textContent("#map-empty-state .map-empty-card")).replace(/\s+/g, " "),
    /Nothing is shared until you turn it on/,
    "the first-run card says nothing is shared until switched on",
  );

  if ((await page.getAttribute("#drawer-toggle", "aria-expanded")) === "true") {
    await page.click("#drawer-toggle");
  }
  await page.evaluate(() => document.getElementById("map-empty-state").classList.add("hidden"));

  // Save a place from the place sheet, then look at it under Today.
  await page.waitForTimeout(200);
  await page.mouse.click(300, 400);
  await page.waitForSelector("#place-sheet:not(.hidden)", { timeout: 5000 });
  await page.click("#place-save");
  await sleep(300);
  await page.click('.tab[data-tab="today"]');
  await page.waitForSelector("#saved-list li", { timeout: 5000 });

  assert.equal(
    (await page.textContent("#saved-list .group-label")).trim(),
    "place",
    "saved places sit under their category heading",
  );
  const leaveNow = page.locator("#saved-list .go-now");
  assert.equal(await leaveNow.count(), 1, "each saved place has a Leave now action");

  await leaveNow.first().click();
  await page.waitForSelector("#route-panel:not(.hidden)", { timeout: 5000 });
  assert.ok(await page.isVisible("#route-panel"), "Leave now opens the route panel");

  await browser.close();
  console.log("PASS  first-run welcome card, saved places under category headings, and Leave now");
})().catch((error) => {
  console.error(error);
  process.exit(1);
});
