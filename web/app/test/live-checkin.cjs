// Live check for one-tap check-ins from the place sheet and the Chats badge:
//   - the Chats tab label stays "Chats" and its count badge is hidden at zero
//   - "Check in here" on a place records one manual check-in for this account
// The reverse-geocode proxy is stubbed, so the check needs no tiles or geocoder.
const assert = require("node:assert/strict");
const { chromium } = require("playwright");

const base = process.env.PINPOINT_BASE_URL || "http://127.0.0.1:8080";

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
  await page.fill("#register-email", `live-checkin-${Date.now()}@example.invalid`);
  await page.fill("#register-name", "Live Checkin");
  await page.fill("#register-password", "Live-Checkin-2026!");
  await page.click('#register-form button[type="submit"]');
  await page.waitForSelector("#app-panel:not(.hidden)", { timeout: 15000 });

  if ((await page.getAttribute("#drawer-toggle", "aria-expanded")) === "true") {
    await page.click("#drawer-toggle");
  }
  await page.evaluate(() => document.getElementById("map-empty-state").classList.add("hidden"));

  assert.equal(await page.textContent("#chats-label"), "Chats", "the Chats label stays plain");
  assert.ok(await page.isHidden("#chats-badge"), "no unread badge at zero");

  await page.waitForTimeout(200);
  await page.mouse.click(300, 400);
  await page.waitForSelector("#place-sheet:not(.hidden)", { timeout: 5000 });
  await page.click("#place-check-in");
  await page.waitForFunction(
    () => document.getElementById("status")?.textContent.startsWith("Checked in at"),
    { timeout: 8000 },
  );
  assert.equal(
    await page.textContent("#status"),
    "Checked in at Test place. Only you can see your check-ins.",
    "the confirmation names the place",
  );

  const checkIns = await page.evaluate(async () => {
    const res = await fetch("/api/v1/locations/check-ins", { credentials: "same-origin" });
    return res.json();
  });
  assert.equal(checkIns.length, 1, "one check-in is recorded for this account");
  assert.equal(checkIns[0].note, "Test place", "the check-in carries the place name");
  assert.equal(checkIns[0].kind, "manual", "a one-tap check-in is a manual check-in");

  await browser.close();
  console.log("PASS  live one-tap check-in from the place sheet, and the Chats badge stays hidden at zero");
})().catch((error) => {
  console.error(error);
  process.exit(1);
});
