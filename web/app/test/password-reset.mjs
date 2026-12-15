// The password-reset steps: a request remembers its address, a wrong code keeps the step,
// a confirmed reset ends it, and the authenticator code is sent only when typed. Run against a
// fake API, with no browser. The app's wiring is checked as text.
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { createPasswordReset } from "../password-reset.js";

let failures = 0;
async function check(name, fn) {
  try {
    await fn();
    console.log(`PASS  ${name}`);
  } catch (error) {
    failures += 1;
    console.error(`FAIL  ${name}: ${error.message}`);
  }
}

// A fake of the app's api(): `routes` maps "METHOD /path" to a function that returns the
// answer or throws an Error carrying the server's `code`.
function fakeApi(routes = {}) {
  const calls = [];
  const api = async (path, options = {}) => {
    const method = options.method || "GET";
    calls.push({ method, path, body: options.body });
    const route = routes[`${method} ${path}`];
    if (!route) throw new Error(`no fake route for ${method} ${path}`);
    return route(options);
  };
  return { api, calls };
}

function serverError(code, message = "refused") {
  const error = new Error(message);
  error.code = code;
  return error;
}

const REQUEST = "POST /api/v1/auth/password/reset/request";
const CONFIRM = "POST /api/v1/auth/password/reset/confirm";
const ACCEPTED = () => ({ status: "accepted", expires_in_seconds: 900 });
const DONE = () => ({ message: "Password changed. Sign in with the new password." });

await check("a request sends the address and remembers it for the code", async () => {
  const { api, calls } = fakeApi({ [REQUEST]: ACCEPTED });
  const reset = createPasswordReset({ api });
  const answer = await reset.request("owner@example.org");
  assert.deepEqual(calls[0].body, { email: "owner@example.org" });
  assert.equal(reset.address, "owner@example.org");
  assert.deepEqual(answer, { expiresInSeconds: 900 });
});

await check("a request that the server refuses remembers nothing", async () => {
  const { api } = fakeApi({
    [REQUEST]: () => {
      throw serverError("EMAIL_UNAVAILABLE", "Password reset by email is off on this server.");
    },
  });
  const reset = createPasswordReset({ api });
  await assert.rejects(reset.request("owner@example.org"), { code: "EMAIL_UNAVAILABLE" });
  assert.equal(reset.address, null);
});

await check("a confirm needs a request first", async () => {
  const { api, calls } = fakeApi({});
  const reset = createPasswordReset({ api });
  await assert.rejects(
    reset.confirm({ code: "123456", newPassword: "New-pass-1", confirmPassword: "New-pass-1" }),
    /Ask for a code first/,
  );
  assert.equal(calls.length, 0);
});

await check("a confirm sends the code, the passwords and the address, and no authenticator code unless typed", async () => {
  const { api, calls } = fakeApi({ [REQUEST]: ACCEPTED, [CONFIRM]: DONE });
  const reset = createPasswordReset({ api });
  await reset.request("owner@example.org");
  await reset.confirm({ code: "123456", newPassword: "New-pass-1", confirmPassword: "New-pass-1" });
  assert.deepEqual(calls.at(-1).body, {
    email: "owner@example.org",
    code: "123456",
    new_password: "New-pass-1",
    confirm_password: "New-pass-1",
  });
});

await check("the authenticator code is sent when it is typed", async () => {
  const { api, calls } = fakeApi({ [REQUEST]: ACCEPTED, [CONFIRM]: DONE });
  const reset = createPasswordReset({ api });
  await reset.request("owner@example.org");
  await reset.confirm({
    code: "123456",
    newPassword: "New-pass-1",
    confirmPassword: "New-pass-1",
    totp: "654321",
  });
  assert.equal(calls.at(-1).body.totp_code, "654321");
});

await check("a wrong code keeps the step so it can be corrected", async () => {
  const { api } = fakeApi({
    [REQUEST]: ACCEPTED,
    [CONFIRM]: () => {
      throw serverError("RESET_CODE_INVALID");
    },
  });
  const reset = createPasswordReset({ api });
  await reset.request("owner@example.org");
  await assert.rejects(
    reset.confirm({ code: "000000", newPassword: "New-pass-1", confirmPassword: "New-pass-1" }),
    { code: "RESET_CODE_INVALID" },
  );
  assert.equal(reset.address, "owner@example.org", "the address stays for the next try");
});

await check("a confirmed reset ends the step", async () => {
  const { api } = fakeApi({ [REQUEST]: ACCEPTED, [CONFIRM]: DONE });
  const reset = createPasswordReset({ api });
  await reset.request("owner@example.org");
  const answer = await reset.confirm({
    code: "123456",
    newPassword: "New-pass-1",
    confirmPassword: "New-pass-1",
  });
  assert.deepEqual(answer, DONE());
  assert.equal(reset.address, null);
});

await check("forget ends the step without a server call", async () => {
  const { api, calls } = fakeApi({ [REQUEST]: ACCEPTED });
  const reset = createPasswordReset({ api });
  await reset.request("owner@example.org");
  reset.forget();
  assert.equal(reset.address, null);
  assert.equal(calls.length, 1, "only the request was made");
});

await check("the app shows the reset from this module and keeps the server's code", async () => {
  const app = await readFile(new URL("../app.js", import.meta.url), "utf8");
  const has = (pattern, label) => {
    if (!pattern.test(app)) throw new Error(`missing: ${label}`);
  };
  has(/import \{ createPasswordReset \} from "\.\/password-reset\.js";/, "the import");
  has(/const passwordReset = createPasswordReset\(\{ api \}\);/, "the controller");
  has(/\$\("reset-toggle"\)\?\.addEventListener\("click", showResetRequest\);/, "the toggle");
  has(/\$\("reset-request-form"\)\.addEventListener\("submit", requestPasswordReset\);/, "the request form");
  has(/\$\("reset-confirm-form"\)\.addEventListener\("submit", confirmPasswordReset\);/, "the confirm form");
});

await check("the sign-in page has the reset forms and the toggle", async () => {
  const html = await readFile(new URL("../index.html", import.meta.url), "utf8");
  const has = (pattern, label) => {
    if (!pattern.test(html)) throw new Error(`missing: ${label}`);
  };
  has(/<button type="button" id="reset-toggle"/, "the toggle button");
  has(/<form id="reset-request-form" class="hidden">/, "the request form");
  has(/<form id="reset-confirm-form" class="hidden">/, "the confirm form");
  has(/id="reset-code"/, "the code field");
  has(/id="reset-new-password"/, "the new password field");
});

if (failures > 0) {
  console.error(`${failures} password-reset check(s) failed`);
  process.exitCode = 1;
}
