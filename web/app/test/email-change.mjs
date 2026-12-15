// The email-change step: a reload restores the waiting code, Cancel reaches the
// server, and a code the server has ended returns the page to the request step.
// Run against a fake API, with no browser. The app wiring is checked as text.
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { createEmailChange } from "../email-change.js";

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

// A fake of the app's api(): `routes` maps "METHOD /path" to a function that returns
// the answer or throws an Error carrying the server's `code`.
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

const WAITING = { pending: true, new_email: "new@example.org", expires_in_seconds: 600 };

await check("a reload restores the waiting code from the server", async () => {
  const { api } = fakeApi({ "GET /api/v1/auth/email/change": () => WAITING });
  const change = createEmailChange({ api });
  const restored = await change.load();
  assert.deepEqual(restored, { newEmail: "new@example.org", expiresInSeconds: 600 });
  assert.deepEqual(change.pending, restored);
});

await check("no waiting code when the server has none", async () => {
  const { api } = fakeApi({ "GET /api/v1/auth/email/change": () => ({ pending: false }) });
  const change = createEmailChange({ api });
  assert.equal(await change.load(), null);
  assert.equal(change.pending, null);
});

await check("the request sends the address and password, and the code only with two-factor", async () => {
  const { api, calls } = fakeApi({
    "POST /api/v1/auth/email/change": () => ({ status: "code_sent", expires_in_seconds: 900 }),
  });
  const change = createEmailChange({ api });
  await change.request({ newEmail: "new@example.org", password: "pw" });
  assert.deepEqual(calls[0].body, { new_email: "new@example.org", current_password: "pw" });
  await change.request({ newEmail: "new@example.org", password: "pw", totp: "123456" });
  assert.deepEqual(calls[1].body, {
    new_email: "new@example.org",
    current_password: "pw",
    totp_code: "123456",
  });
});

await check("a request leaves the step open with the server's wait", async () => {
  const { api } = fakeApi({
    "POST /api/v1/auth/email/change": () => ({ status: "code_sent", expires_in_seconds: 900 }),
  });
  const change = createEmailChange({ api });
  const pending = await change.request({ newEmail: "new@example.org", password: "pw" });
  assert.deepEqual(pending, { newEmail: "new@example.org", expiresInSeconds: 900 });
});

await check("a wrong code keeps the step so it can be corrected", async () => {
  const { api } = fakeApi({
    "GET /api/v1/auth/email/change": () => WAITING,
    "POST /api/v1/auth/email/confirm": () => {
      throw serverError("EMAIL_CODE_INVALID");
    },
  });
  const change = createEmailChange({ api });
  await change.load();
  await assert.rejects(change.confirm("000000"), { code: "EMAIL_CODE_INVALID" });
  assert.ok(change.pending, "the code step stays open");
});

for (const code of ["EMAIL_CODE_EXPIRED", "EMAIL_NO_PENDING", "EMAIL_TAKEN"]) {
  await check(`a code the server ended (${code}) returns to the request step`, async () => {
    const { api } = fakeApi({
      "GET /api/v1/auth/email/change": () => WAITING,
      "POST /api/v1/auth/email/confirm": () => {
        throw serverError(code);
      },
    });
    const change = createEmailChange({ api });
    await change.load();
    await assert.rejects(change.confirm("123456"), { code });
    assert.equal(change.pending, null);
  });
}

await check("a confirmed change clears the step and returns the updated user", async () => {
  const user = { id: 7, email: "new@example.org" };
  const { api } = fakeApi({
    "GET /api/v1/auth/email/change": () => WAITING,
    "POST /api/v1/auth/email/confirm": () => user,
  });
  const change = createEmailChange({ api });
  await change.load();
  assert.deepEqual(await change.confirm("123456"), user);
  assert.equal(change.pending, null);
});

await check("Cancel reaches the server and then clears the step", async () => {
  const { api, calls } = fakeApi({
    "GET /api/v1/auth/email/change": () => WAITING,
    "DELETE /api/v1/auth/email/change": () => ({ status: "cancelled" }),
  });
  const change = createEmailChange({ api });
  await change.load();
  await change.cancel();
  assert.equal(calls.at(-1).method, "DELETE");
  assert.equal(change.pending, null);
});

await check("Cancel with no waiting code makes no request", async () => {
  const { api, calls } = fakeApi({});
  const change = createEmailChange({ api });
  await change.cancel();
  assert.equal(calls.length, 0);
});

await check("a failed Cancel keeps the step and reports the failure", async () => {
  const { api } = fakeApi({
    "GET /api/v1/auth/email/change": () => WAITING,
    "DELETE /api/v1/auth/email/change": () => {
      throw serverError("STORE_UNAVAILABLE", "offline");
    },
  });
  const change = createEmailChange({ api });
  await change.load();
  await assert.rejects(change.cancel(), { message: "offline" });
  assert.ok(change.pending, "the step stays open until the server agrees");
});

await check("forget drops the local step without a server call", async () => {
  const { api, calls } = fakeApi({ "GET /api/v1/auth/email/change": () => WAITING });
  const change = createEmailChange({ api });
  await change.load();
  change.forget();
  assert.equal(change.pending, null);
  assert.equal(calls.length, 1, "only the load call was made");
});

await check("the app hands the server's error code to the module and no longer keeps its own copy", async () => {
  const source = await readFile(new URL("../app.js", import.meta.url), "utf8");
  assert.match(source, /import \{ createEmailChange \} from "\.\/email-change\.js";/);
  assert.match(source, /failure\.code = err\?\.error\?\.code;/);
  assert.doesNotMatch(source, /pendingEmailChange/);
  assert.match(source, /emailChange\.forget\(\);/);
  assert.match(source, /loadEmailChange\(\);/);
});

if (failures > 0) {
  console.error(`${failures} email-change check(s) failed`);
  process.exitCode = 1;
}
