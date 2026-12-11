// Live check for the reading position in a chat: when the reader has scrolled up
// and the thread reloads (a new message, or the app coming back to the foreground),
// the chat stays where the reader is. It only jumps to the newest message when the
// reader was already at the bottom. Friends and threads are stubbed.
const assert = require("node:assert/strict");
const { chromium } = require("playwright");

const base = process.env.PINPOINT_BASE_URL || "http://127.0.0.1:8080";
const BOB = { id: 9001, name: "Bob Demo" };

function envelopes(fromId, toId) {
  const rows = [];
  for (let id = fromId; id <= toId; id += 1) {
    rows.push({
      id,
      sender_id: BOB.id,
      recipient_id: 1,
      ephemeral_public_key: "x",
      salt_to: "x",
      nonce_to: "x",
      ciphertext_to: "x",
      salt_from: "x",
      nonce_from: "x",
      ciphertext_from: "x",
      signature: "x",
      created_at: "2026-12-01T10:00:00Z",
      read_at: "2026-12-01T10:00:00Z",
    });
  }
  return rows;
}

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

(async () => {
  const browser = await chromium.launch();
  const context = await browser.newContext({
    viewport: { width: 1100, height: 800 },
    serviceWorkers: "block",
  });
  const page = await context.newPage();
  let threadLoads = 0;

  await page.route("**/api/v1/friendships/**", (route) =>
    route.fulfill({
      status: 200,
      contentType: "application/json",
      body: JSON.stringify([
        { id: 1, requester_id: BOB.id, receiver_id: 1, requester_name: BOB.name, receiver_name: "Me", status: "accepted" },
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
        conversations: [{ user_id: BOB.id, full_name: BOB.name, username: "bob", unread: 0, last_message_at: null }],
      }),
    }),
  );
  await page.route("**/api/v1/messages/unread*", (route) =>
    route.fulfill({ status: 200, contentType: "application/json", body: JSON.stringify({ unread: 0 }) }),
  );
  await page.route(`**/api/v1/messages/${BOB.id}*`, (route) => {
    threadLoads += 1;
    return route.fulfill({
      status: 200,
      contentType: "application/json",
      body: JSON.stringify({
        peer: { user_id: BOB.id, full_name: BOB.name, username: "bob", key: null },
        messages: envelopes(51, 100),
      }),
    });
  });

  await page.goto(base, { waitUntil: "networkidle" });
  await page.click("#register-toggle");
  await page.fill("#register-email", `live-scroll-${Date.now()}@example.invalid`);
  await page.fill("#register-name", "Live Scroll");
  await page.fill("#register-password", "Live-Scroll-2026!");
  await page.click('#register-form button[type="submit"]');
  await page.waitForSelector("#app-panel:not(.hidden)", { timeout: 15000 });

  await page.click('.tab[data-tab="chats"]');
  await page.locator("#conversations-list button", { hasText: BOB.name }).waitFor({ timeout: 5000 });
  await page.locator("#conversations-list button", { hasText: BOB.name }).dispatchEvent("click");
  await page.waitForFunction(
    () => document.querySelectorAll("#message-thread .message-row").length === 50,
    null,
    { timeout: 5000 },
  );

  const scrollable = await page.evaluate(() => {
    const c = document.getElementById("message-thread");
    return c.scrollHeight - c.clientHeight;
  });
  assert.ok(scrollable > 200, `the thread must be scrollable for this check (overflow ${scrollable}px)`);

  // The reader scrolls up to read older text.
  await page.evaluate(() => {
    document.getElementById("message-thread").scrollTop = 0;
  });
  const before = await threadLoads;

  // The app comes back to the foreground: it reloads the open thread.
  await page.evaluate(() => document.dispatchEvent(new Event("visibilitychange")));
  for (let waited = 0; threadLoads <= before && waited < 50; waited += 1) {
    await sleep(100);
  }
  assert.ok(threadLoads > before, "the open thread reloads on the foreground signal");
  await sleep(400);

  const top = await page.evaluate(() => document.getElementById("message-thread").scrollTop);
  assert.ok(top < 40, `the reader stays where they scrolled to, not at the newest message (scrollTop ${top})`);

  await browser.close();
  console.log("PASS  a reload keeps a reader who scrolled up where they are");
})().catch((error) => {
  console.error(error);
  process.exit(1);
});
