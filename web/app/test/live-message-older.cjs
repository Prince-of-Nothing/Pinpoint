// Live check for "Load older messages": a conversation longer than one page shows
// its newest page first, the button asks for the page before the oldest message
// shown (before_id), the older page is prepended, and the button goes away once
// the start of the conversation is reached. Friends and threads are stubbed.
const assert = require("node:assert/strict");
const { chromium } = require("playwright");

const base = process.env.PINPOINT_BASE_URL || "http://127.0.0.1:8080";
const BOB = { id: 9001, name: "Bob Demo" };
const PAGE = 50;

// Oldest first, as the server returns a page. Ids are consecutive so paging is checkable.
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

(async () => {
  const browser = await chromium.launch();
  const context = await browser.newContext({
    viewport: { width: 1100, height: 800 },
    serviceWorkers: "block",
  });
  const page = await context.newPage();
  const beforeIds = [];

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
    const url = new URL(route.request().url());
    const before = url.searchParams.get("before_id");
    const limit = Number(url.searchParams.get("limit") || PAGE);
    let messages;
    if (before) {
      beforeIds.push(Number(before));
      // The page before the boundary: the ten messages that are older still.
      messages = envelopes(Number(before) - 10, Number(before) - 1);
    } else {
      // The newest page: 100 messages in the conversation, so ids 51..100.
      messages = envelopes(101 - limit, 100);
    }
    return route.fulfill({
      status: 200,
      contentType: "application/json",
      body: JSON.stringify({
        peer: { user_id: BOB.id, full_name: BOB.name, username: "bob", key: null },
        messages,
      }),
    });
  });

  await page.goto(base, { waitUntil: "networkidle" });
  await page.click("#register-toggle");
  await page.fill("#register-email", `live-message-older-${Date.now()}@example.invalid`);
  await page.fill("#register-name", "Live Older");
  await page.fill("#register-password", "Live-Older-2026!");
  await page.click('#register-form button[type="submit"]');
  await page.waitForSelector("#app-panel:not(.hidden)", { timeout: 15000 });

  await page.click('.tab[data-tab="chats"]');
  await page.locator("#conversations-list button", { hasText: BOB.name }).waitFor({ timeout: 5000 });
  await page.locator("#conversations-list button", { hasText: BOB.name }).dispatchEvent("click");

  await page.waitForFunction(
    (count) => document.querySelectorAll("#message-thread .message-row").length === count,
    PAGE,
    { timeout: 5000 },
  );
  assert.equal(
    await page.locator("#message-thread .message-older").count(),
    1,
    "a full first page offers Load older messages",
  );

  await page.locator("#message-thread .message-older").dispatchEvent("click");
  await page.waitForFunction(
    (count) => document.querySelectorAll("#message-thread .message-row").length === count,
    PAGE + 10,
    { timeout: 5000 },
  );
  assert.deepEqual(beforeIds, [51], "the older page is requested before the oldest message shown");
  assert.equal(
    await page.locator("#message-thread .message-older").count(),
    0,
    "the button goes away at the start of the conversation",
  );

  await browser.close();
  console.log("PASS  Load older messages prepends the page before the oldest message shown");
})().catch((error) => {
  console.error(error);
  process.exit(1);
});
