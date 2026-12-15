// Live end-to-end check for encrypted messages between two real accounts, on a
// running server. Alice and Bob register, become friends, and exchange a message in
// both directions, decrypted on each side. Then the composer gate is checked: while
// Bob's conversation is still loading, Send is closed, a draft does not survive
// reopening the conversation, and nothing is posted until the thread has loaded.
const assert = require("node:assert/strict");
const { chromium } = require("playwright");

const base = process.env.PINPOINT_BASE_URL || "http://127.0.0.1:8080";
const PASSWORD = "Live-E2E-Pass-2026!";
const SLOW_MS = 1500;

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

async function register(page, label) {
  const stamp = `${Date.now()}-${label}`;
  await page.goto(base, { waitUntil: "networkidle" });
  await page.click("#register-toggle");
  await page.fill("#register-email", `live-e2e-${stamp}@example.invalid`);
  await page.fill("#register-name", `${label} E2E`);
  await page.fill("#register-password", PASSWORD);
  // app.js is a module, so its state is not reachable from the page; read the
  // register response instead, which carries the account and its CSRF token.
  const [response] = await Promise.all([
    page.waitForResponse(
      (res) => res.request().method() === "POST" && new URL(res.url()).pathname === "/api/v1/auth/register",
      { timeout: 15000 },
    ),
    page.click('#register-form button[type="submit"]'),
  ]);
  const body = await response.json();
  await page.waitForSelector("#app-panel:not(.hidden)", { timeout: 15000 });
  return {
    id: body.user.id,
    username: body.user.username,
    fullName: body.user.full_name,
    csrf: body.csrf_token,
  };
}

async function api(page, method, path, csrf, body) {
  return page.evaluate(
    async ({ method, path, csrf, body }) => {
      const res = await fetch(path, {
        method,
        headers: { "Content-Type": "application/json", "X-CSRF-Token": csrf },
        body: body === undefined ? undefined : JSON.stringify(body),
        credentials: "same-origin",
      });
      return { status: res.status, body: await res.json().catch(() => null) };
    },
    { method, path, csrf, body },
  );
}

async function openChats(page, friendName) {
  await page.click('.tab[data-tab="chats"]');
  const row = page.locator("#conversations-list button", { hasText: friendName });
  await row.waitFor({ timeout: 10000 });
  return row;
}

async function waitForComposer(page) {
  await page.waitForFunction(
    () => {
      const send = document.querySelector("#message-form button[type=submit]");
      return send && !send.disabled;
    },
    null,
    { timeout: 15000 },
  );
}

async function threadText(page) {
  return page.textContent("#message-thread");
}

(async () => {
  const browser = await chromium.launch();
  const contextA = await browser.newContext({ viewport: { width: 1100, height: 800 }, serviceWorkers: "block" });
  const contextB = await browser.newContext({ viewport: { width: 1100, height: 800 }, serviceWorkers: "block" });
  const alicePage = await contextA.newPage();
  const bobPage = await contextB.newPage();

  const alice = await register(alicePage, "Alice");
  const bob = await register(bobPage, "Bob");

  // Alice asks Bob to be friends; Bob accepts.
  const request = await api(alicePage, "POST", "/api/v1/friendships/", alice.csrf, {
    receiver_username: bob.username,
  });
  assert.equal(request.status, 201, `friend request: ${JSON.stringify(request)}`);
  const accept = await api(bobPage, "POST", `/api/v1/friendships/${request.body.id}/respond`, bob.csrf, {
    action: "accept",
  });
  assert.equal(accept.status, 200, `accept: ${JSON.stringify(accept)}`);

  // Reload so both sides see the friendship and publish their message keys.
  await alicePage.reload({ waitUntil: "networkidle" });
  await bobPage.reload({ waitUntil: "networkidle" });
  await alicePage.waitForSelector("#app-panel:not(.hidden)", { timeout: 15000 });
  await bobPage.waitForSelector("#app-panel:not(.hidden)", { timeout: 15000 });

  // Alice writes to Bob. Send opens only once Bob's key has loaded.
  const bobRowA = await openChats(alicePage, bob.fullName);
  await bobRowA.dispatchEvent("click");
  await waitForComposer(alicePage);
  await alicePage.fill("#message-input", "Hello from Alice");
  await alicePage.press("#message-input", "Enter");
  await alicePage.waitForFunction(
    () => document.getElementById("message-thread").textContent.includes("Hello from Alice"),
    null,
    { timeout: 10000 },
  );

  // Bob reads it, decrypted.
  const aliceRowB = await openChats(bobPage, alice.fullName);
  await aliceRowB.dispatchEvent("click");
  await bobPage.waitForFunction(
    () => document.getElementById("message-thread").textContent.includes("Hello from Alice"),
    null,
    { timeout: 10000 },
  );

  // Composer gate: Alice reopens Bob's conversation with the reply slowed down.
  let postsToMessages = 0;
  alicePage.on("request", (req) => {
    if (req.method() === "POST" && new URL(req.url()).pathname === "/api/v1/messages") postsToMessages += 1;
  });
  await alicePage.route(`**/api/v1/messages/${bob.id}*`, async (route) => {
    await sleep(SLOW_MS);
    await route.continue();
  });
  await alicePage.fill("#message-input", "stale draft");
  await bobRowA.dispatchEvent("click");
  const reopened = await alicePage.evaluate(() => ({
    draft: document.getElementById("message-input").value,
    sendDisabled: document.querySelector("#message-form button[type=submit]").disabled,
  }));
  assert.equal(reopened.draft, "stale draft", "unsent text stays with its friend when the conversation is reopened");
  assert.equal(reopened.sendDisabled, true, "Send is closed while the conversation loads");

  await alicePage.fill("#message-input", "too early");
  await alicePage.press("#message-input", "Enter");
  await sleep(300);
  assert.equal(
    await alicePage.textContent("#message-status"),
    "Loading this conversation…",
    "the status line says why Send is closed while the conversation loads",
  );
  assert.equal(postsToMessages, 0, "nothing is posted while the conversation loads");

  await waitForComposer(alicePage);
  await alicePage.fill("#message-input", "Second from Alice");
  await alicePage.click("#message-form button[type=submit]");
  await alicePage.waitForFunction(
    () => document.getElementById("message-thread").textContent.includes("Second from Alice"),
    null,
    { timeout: 10000 },
  );
  assert.equal(postsToMessages, 1, "one message is posted once the conversation has loaded");
  assert.match(await threadText(alicePage), /Hello from Alice/, "the earlier message is still shown");

  await browser.close();
  console.log("PASS  two accounts exchange encrypted messages, and the composer waits for the thread to load");
})().catch((error) => {
  console.error(error);
  process.exit(1);
});
