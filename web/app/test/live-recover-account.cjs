// Live check for account recovery: an anonymous account's recovery code signs the
// same account back in on a fresh session.
//   1. an anonymous account shows its recovery code in the blocking dialog
//   2. the person confirms the code is stored, and the dialog closes
//   3. sign out, then recover with the code: the same account is back
const assert = require("node:assert/strict");
const { chromium } = require("playwright");

const base = process.env.PINPOINT_BASE_URL || "http://127.0.0.1:8080";

(async () => {
  const browser = await chromium.launch();
  const context = await browser.newContext({
    viewport: { width: 1280, height: 800 },
    serviceWorkers: "block",
  });
  const page = await context.newPage();

  await page.goto(base, { waitUntil: "networkidle" });
  await page.click("#anonymous");
  await page.waitForSelector("#recovery-panel:not(.hidden)", { timeout: 15000 });
  const code = (await page.textContent("#recovery-code")).trim();
  assert.ok(code.length >= 8, "the recovery code is shown once in the dialog");

  await page.check("#recovery-ack");
  await page.click("#recovery-dismiss");
  await page.waitForSelector("#recovery-panel", { state: "hidden", timeout: 5000 });
  await page.waitForSelector("#app-panel:not(.hidden)", { timeout: 15000 });
  const handle = (await page.textContent("#user-handle")).trim();
  assert.ok(handle.startsWith("@"), "the account has a public handle");

  // Sign out, then recover the same account with the code.
  await page.click("#session-bar summary");
  await page.click("#logout");
  await page.waitForSelector("#login-panel:not(.hidden)", { timeout: 15000 });
  await page.click("#recover-toggle");
  await page.fill("#recover-code", code);
  await page.click('#recover-form button[type="submit"]');
  await page.waitForSelector("#app-panel:not(.hidden)", { timeout: 15000 });
  assert.equal((await page.textContent("#user-handle")).trim(), handle, "recovery signs back into the same account");

  await browser.close();
  console.log("PASS  the recovery code signs the same anonymous account back in");
})().catch((error) => {
  console.error(error);
  process.exit(1);
});
