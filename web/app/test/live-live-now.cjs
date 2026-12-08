// Live check for "Live now" in People: a friend who shares with you appears first,
// with the precision of the share and how long it lasts.
//   1. two accounts become friends
//   2. the sharer turns on an approximate, one-hour share and publishes a location
//   3. the viewer's panel shows "Live now" first, with "1 sharing" and the share's terms
const assert = require("node:assert/strict");
const { chromium } = require("playwright");

const base = process.env.PINPOINT_BASE_URL || "http://127.0.0.1:8080";
const HOME = { latitude: 47.0105, longitude: 28.8638 };
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

async function registerAccount(browser, label) {
  const context = await browser.newContext({
    viewport: { width: 1440, height: 900 },
    serviceWorkers: "block",
    permissions: ["geolocation"],
    geolocation: HOME,
  });
  const page = await context.newPage();
  await page.goto(base, { waitUntil: "networkidle" });
  await page.click("#register-toggle");
  await page.fill("#register-email", `live-now-${label}-${Date.now()}@example.invalid`);
  await page.fill("#register-name", `Live ${label}`);
  await page.fill("#register-password", "Live-Now-2026!");
  await page.click('#register-form button[type="submit"]');
  await page.waitForSelector("#app-panel:not(.hidden)", { timeout: 15000 });
  await sleep(600);
  return { context, page };
}

(async () => {
  const browser = await chromium.launch();
  const viewer = await registerAccount(browser, "viewer");
  const sharer = await registerAccount(browser, "sharer");

  // 1. Friendship: the sharer asks, the viewer accepts.
  const viewerHandle = (await viewer.page.textContent("#user-handle")).replace("@", "").trim();
  await sharer.page.fill("#friend-username", viewerHandle);
  await sharer.page.click("#friend-form button[type=submit]");
  await sleep(1200);
  await viewer.page.reload({ waitUntil: "networkidle" });
  await viewer.page.waitForSelector("#app-panel:not(.hidden)", { timeout: 15000 });
  await viewer.page.locator("#friends-list button", { hasText: "Accept" }).first().click();
  await sleep(1000);

  // 2. The sharer turns on an approximate, one-hour share and publishes a location.
  await sharer.page.reload({ waitUntil: "networkidle" });
  await sharer.page.waitForSelector("#app-panel:not(.hidden)", { timeout: 15000 });
  await sharer.page.locator("#friends-list .row-menu summary").first().click();
  await sharer.page.locator(".row-menu-item", { hasText: "Sharing settings" }).first().click();
  await sharer.page.waitForSelector("#share-sheet:not(.hidden)", { timeout: 5000 });
  await sharer.page.check("#share-enabled");
  await sharer.page.selectOption("#share-precision", "approximate");
  await sharer.page.selectOption("#share-duration", "1");
  // Starting a share asks the person to confirm it first; the test accepts that prompt.
  sharer.page.once("dialog", (dialog) => dialog.accept());
  await sharer.page.click("#share-save");
  await sleep(1200);
  await sharer.page.click("#publish-gps");
  await sleep(1500);

  // 3. The viewer sees Live now first, with the share's precision and time left.
  await viewer.page.reload({ waitUntil: "networkidle" });
  await viewer.page.waitForSelector("#app-panel:not(.hidden)", { timeout: 15000 });
  await sleep(1200);
  const firstCard = await viewer.page.evaluate(() => {
    const cards = [...document.querySelectorAll("#social-drawer .card")].filter(
      (c) => getComputedStyle(c).display !== "none",
    );
    // CSS order moves cards on screen, so compare their top edges rather than DOM order.
    cards.sort((a, b) => a.getBoundingClientRect().top - b.getBoundingClientRect().top);
    return cards[0]?.querySelector("h2")?.textContent.trim();
  });
  assert.equal(firstCard, "Live now", "Live now is the first card in People");
  assert.equal(await viewer.page.textContent("#live-now-count"), "1 sharing", "one friend is sharing");
  const row = (await viewer.page.textContent("#locations-list li")).replace(/\s+/g, " ");
  assert.match(
    row,
    /Approximate location · (1 h left|\d+ min left)/,
    `the row shows precision and time left, got: ${row}`,
  );

  await browser.close();
  console.log("PASS  live now lists a sharing friend first, with precision and time left");
})().catch((error) => {
  console.error(error);
  process.exit(1);
});
