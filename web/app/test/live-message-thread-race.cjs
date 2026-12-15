// Live check for the conversation race: a slow reply for one friend must not
// replace the conversation the sheet shows for the friend tapped last, and the
// composer must stay closed until that friend's thread has loaded with a key.
// Friends, conversations and threads are stubbed, so no second account is needed.
const assert = require("node:assert/strict");
const { chromium } = require("playwright");

const base = process.env.PINPOINT_BASE_URL || "http://127.0.0.1:8080";
const BOB = { id: 9001, name: "Bob Demo" };
const CAROL = { id: 9002, name: "Carol Demo" };
const SLOW_MS = 2500;

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

(async () => {
  const browser = await chromium.launch();
  const context = await browser.newContext({
    viewport: { width: 1100, height: 800 },
    serviceWorkers: "block",
  });
  const page = await context.newPage();

  await page.route("**/api/v1/friendships/**", (route) =>
    route.fulfill({
      status: 200,
      contentType: "application/json",
      body: JSON.stringify([
        { id: 1, requester_id: BOB.id, receiver_id: 1, requester_name: BOB.name, receiver_name: "Me", status: "accepted" },
        { id: 2, requester_id: CAROL.id, receiver_id: 1, requester_name: CAROL.name, receiver_name: "Me", status: "accepted" },
      ]),
    }),
  );
  await page.route("**/api/v1/messages/key", (route) =>
    route.fulfill({ status: 200, contentType: "application/json", body: "{}" }),
  );
  await page.route("**/api/v1/messages/conversations*", (route) =>
    route.fulfill({
      status: 200,
      contentType: "application/json",
      body: JSON.stringify({
        conversations: [
          { user_id: BOB.id, full_name: BOB.name, username: "bob", unread: 0, last_message_at: null },
          { user_id: CAROL.id, full_name: CAROL.name, username: "carol", unread: 0, last_message_at: null },
        ],
      }),
    }),
  );
  await page.route("**/api/v1/messages/unread*", (route) =>
    route.fulfill({ status: 200, contentType: "application/json", body: JSON.stringify({ unread: 0 }) }),
  );
  // Bob's thread answers late, after the sheet has already moved to Carol.
  await page.route(`**/api/v1/messages/${BOB.id}*`, async (route) => {
    await sleep(SLOW_MS);
    await route.fulfill({
      status: 200,
      contentType: "application/json",
      body: JSON.stringify({
        peer: { user_id: BOB.id, full_name: BOB.name, username: "bob", key: null },
        messages: [],
      }),
    });
  });
  // Carol's thread answers at once, with no key published.
  await page.route(`**/api/v1/messages/${CAROL.id}*`, (route) =>
    route.fulfill({
      status: 200,
      contentType: "application/json",
      body: JSON.stringify({
        peer: { user_id: CAROL.id, full_name: CAROL.name, username: "carol", key: null },
        messages: [],
      }),
    }),
  );

  await page.goto(base, { waitUntil: "networkidle" });
  await page.click("#register-toggle");
  await page.fill("#register-email", `live-thread-race-${Date.now()}@example.invalid`);
  await page.fill("#register-name", "Live Thread");
  await page.fill("#register-password", "Live-Thread-2026!");
  await page.click('#register-form button[type="submit"]');
  await page.waitForSelector("#app-panel:not(.hidden)", { timeout: 15000 });

  await page.click('.tab[data-tab="chats"]');
  const bobRow = page.locator("#conversations-list button", { hasText: BOB.name });
  const carolRow = page.locator("#conversations-list button", { hasText: CAROL.name });
  await bobRow.waitFor({ timeout: 5000 });

  // Tap Bob, then Carol before Bob's reply can arrive.
  await bobRow.dispatchEvent("click");
  await sleep(150);
  await carolRow.dispatchEvent("click");

  // Let Bob's late reply arrive, then check the sheet still shows Carol.
  await sleep(SLOW_MS + 1500);

  const header = await page.textContent("#message-peer");
  assert.equal(header, CAROL.name, "the sheet keeps the friend tapped last");
  const thread = await page.textContent("#message-thread");
  assert.notEqual(thread.trim(), "Loading…", "Carol's conversation finishes loading");
  assert.match(thread, /No messages yet/, "the thread shows Carol's conversation, not Bob's");
  assert.equal(
    await page.evaluate(() => document.querySelector("#message-form button[type=submit]").disabled),
    true,
    "Send stays closed while the friend has no key",
  );

  await browser.close();
  console.log("PASS  a late reply for one friend does not replace the conversation shown for another");
})().catch((error) => {
  console.error(error);
  process.exit(1);
});
