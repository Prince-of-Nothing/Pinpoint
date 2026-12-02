// Live check for the Chats unread badge: a message from a friend shows as one
// unread on the Chats icon, and the tab's name carries the count.
//   1. two accounts become friends
//   2. the sharer sends a message to the viewer
//   3. the viewer's Chats badge shows 1, and the label stays "Chats"
const assert = require("node:assert/strict");
const { chromium } = require("playwright");

const base = process.env.PINPOINT_BASE_URL || "http://127.0.0.1:8080";
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

async function registerAccount(browser, label) {
  const context = await browser.newContext({
    viewport: { width: 1440, height: 900 },
    serviceWorkers: "block",
  });
  const page = await context.newPage();
  await page.goto(base, { waitUntil: "networkidle" });
  await page.click("#register-toggle");
  await page.fill("#register-email", `live-chats-${label}-${Date.now()}@example.invalid`);
  await page.fill("#register-name", `Live ${label}`);
  await page.fill("#register-password", "Live-Chats-2026!");
  await page.click('#register-form button[type="submit"]');
  await page.waitForSelector("#app-panel:not(.hidden)", { timeout: 15000 });
  await sleep(600);
  return { context, page };
}

(async () => {
  const browser = await chromium.launch();
  const viewer = await registerAccount(browser, "viewer");
  const sharer = await registerAccount(browser, "sharer");

  const viewerHandle = (await viewer.page.textContent("#user-handle")).replace("@", "").trim();
  await sharer.page.fill("#friend-username", viewerHandle);
  await sharer.page.click("#friend-form button[type=submit]");
  await sleep(1200);
  await viewer.page.reload({ waitUntil: "networkidle" });
  await viewer.page.waitForSelector("#app-panel:not(.hidden)", { timeout: 15000 });
  await viewer.page.locator("#friends-list button", { hasText: "Accept" }).first().click();
  await sleep(1000);

  await sharer.page.reload({ waitUntil: "networkidle" });
  await sharer.page.waitForSelector("#app-panel:not(.hidden)", { timeout: 15000 });
  await sharer.page.locator("#friends-list button", { hasText: "Message" }).first().click();
  await sharer.page.waitForSelector("#message-sheet:not(.hidden)", { timeout: 10000 });
  await sharer.page.fill("#message-input", "Are you on the way?");
  await sharer.page.click("#message-form button[type=submit]");
  await sleep(2000);

  await viewer.page.reload({ waitUntil: "networkidle" });
  await viewer.page.waitForSelector("#app-panel:not(.hidden)", { timeout: 15000 });
  await sleep(1500);
  const badge = await viewer.page.evaluate(() => {
    const b = document.getElementById("chats-badge");
    return { text: b.textContent.trim(), hidden: b.classList.contains("hidden") };
  });
  assert.equal(badge.hidden, false, "the badge shows when a message is unread");
  assert.equal(badge.text, "1", "the badge counts one unread message");
  assert.equal(await viewer.page.textContent("#chats-label"), "Chats", "the label stays Chats");
  assert.equal(
    await viewer.page.getAttribute('.tab[data-tab="chats"]', "aria-label"),
    "Chats, 1 unread",
    "screen readers hear the count in the tab name",
  );

  await browser.close();
  console.log("PASS  an unread message shows as a count on the Chats icon, and the name carries the count");
})().catch((error) => {
  console.error(error);
  process.exit(1);
});
