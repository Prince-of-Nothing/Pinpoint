// Live check for unsent text: each friend keeps their own draft. Text typed in one
// chat is not shown in another chat, and it is still there when the user comes back,
// including after the sheet is closed. Friends and threads are stubbed.
const assert = require("node:assert/strict");
const { chromium } = require("playwright");

const base = process.env.PINPOINT_BASE_URL || "http://127.0.0.1:8080";
const BOB = { id: 9001, name: "Bob Demo" };
const CAROL = { id: 9002, name: "Carol Demo" };

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

async function openChat(page, name) {
  await page.locator("#conversations-list button", { hasText: name }).dispatchEvent("click");
  await page.waitForFunction(
    (expected) =>
      document.getElementById("message-peer").textContent === expected &&
      document.getElementById("message-thread").textContent.trim() !== "Loading…",
    name,
    { timeout: 5000 },
  );
}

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
  for (const friend of [BOB, CAROL]) {
    await page.route(`**/api/v1/messages/${friend.id}*`, (route) =>
      route.fulfill({
        status: 200,
        contentType: "application/json",
        body: JSON.stringify({
          peer: { user_id: friend.id, full_name: friend.name, username: friend.name.split(" ")[0].toLowerCase(), key: null },
          messages: [],
        }),
      }),
    );
  }

  await page.goto(base, { waitUntil: "networkidle" });
  await page.waitForSelector("#register-toggle", { state: "visible", timeout: 15000 });
  await page.click("#register-toggle");
  await page.waitForSelector("#register-form:not(.hidden)", { timeout: 15000 });
  await page.fill("#register-email", `live-drafts-${Date.now()}@example.invalid`);
  await page.fill("#register-name", "Live Drafts");
  await page.fill("#register-password", "Live-Drafts-2026!");
  await page.click('#register-form button[type="submit"]');
  await page.waitForSelector("#app-panel:not(.hidden)", { timeout: 15000 });

  await page.click('.tab[data-tab="chats"]');
  await page.locator("#conversations-list button", { hasText: BOB.name }).waitFor({ timeout: 5000 });

  const input = () => page.inputValue("#message-input");

  await openChat(page, BOB.name);
  await page.fill("#message-input", "for bob");

  await openChat(page, CAROL.name);
  assert.equal(await input(), "", "Bob's unsent text does not show in Carol's chat");
  await page.fill("#message-input", "for carol");

  await openChat(page, BOB.name);
  assert.equal(await input(), "for bob", "Bob's unsent text is still there when the chat is reopened");

  await openChat(page, CAROL.name);
  assert.equal(await input(), "for carol", "Carol's unsent text stays with Carol");

  // Closing the sheet keeps the text too.
  await page.click("#message-close");
  await openChat(page, BOB.name);
  assert.equal(await input(), "for bob", "the draft survives closing the sheet");

  await browser.close();
  console.log("PASS  each friend keeps their own unsent text");
})().catch((error) => {
  console.error(error);
  process.exit(1);
});
