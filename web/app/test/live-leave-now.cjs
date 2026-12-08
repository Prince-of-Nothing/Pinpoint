// Live check for Leave now end to end: with a located start, a saved place
// routes from the person's location, draws its steps, and starts guidance.
// The reverse-geocode proxy is stubbed; routing uses the server's route endpoint.
const assert = require("node:assert/strict");
const { chromium } = require("playwright");

const base = process.env.PINPOINT_BASE_URL || "http://127.0.0.1:8080";
const HOME = { latitude: 47.0105, longitude: 28.8638 };
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

(async () => {
  const browser = await chromium.launch();
  const context = await browser.newContext({
    viewport: { width: 1280, height: 800 },
    serviceWorkers: "block",
    permissions: ["geolocation"],
    geolocation: HOME,
  });
  const page = await context.newPage();

  await page.route("**/map/reverse*", (route) =>
    route.fulfill({
      status: 200,
      contentType: "application/json",
      body: JSON.stringify({
        short_name: "Test place",
        display_name: "Test place, Chișinău",
        latitude: 47.0245,
        longitude: 28.8322,
        distance_m: 900,
      }),
    }),
  );

  await page.goto(base, { waitUntil: "networkidle" });
  await page.click("#register-toggle");
  await page.fill("#register-email", `live-leave-${Date.now()}@example.invalid`);
  await page.fill("#register-name", "Live Leave");
  await page.fill("#register-password", "Live-Leave-2026!");
  await page.click('#register-form button[type="submit"]');
  await page.waitForSelector("#app-panel:not(.hidden)", { timeout: 15000 });
  await sleep(600);
  await page.waitForSelector("#map-empty-state:not(.hidden)", { timeout: 8000 });
  await page.evaluate(() => document.getElementById("map-empty-state").classList.add("hidden"));
  if ((await page.getAttribute("#drawer-toggle", "aria-expanded")) === "true") {
    await page.click("#drawer-toggle");
  }

  // Save a place from the place sheet, then use Leave now from Today.
  await page.waitForTimeout(200);
  await page.mouse.click(300, 400);
  await page.waitForSelector("#place-sheet:not(.hidden)", { timeout: 5000 });
  await page.click("#place-save");
  await sleep(300);
  await page.click('.tab[data-tab="today"]');
  await page.waitForSelector("#saved-list .go-now", { timeout: 5000 });
  await page.locator("#saved-list .go-now").first().click();

  // The route is drawn with its steps, and guidance starts from the located origin.
  await page.waitForFunction(() => document.querySelectorAll("#route-steps li").length > 0, null, { timeout: 20000 });
  assert.equal(await page.inputValue("#route-from"), "My location", "the route starts from the person's location");
  await page.waitForSelector("#nav-banner:not(.hidden)", { timeout: 10000 });
  assert.match(
    await page.textContent("#route-summary"),
    /driving/,
    "the route summary shows the duration and mode",
  );

  await browser.close();
  console.log("PASS  Leave now routes from my location, draws the steps, and starts guidance");
})().catch((error) => {
  console.error(error);
  process.exit(1);
});
