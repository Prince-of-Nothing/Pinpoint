// The account-deletion form's checks, run with no browser. An email account must type its
// password, and the message says so, instead of the server's "Current password is incorrect."
// An anonymous account has no password to type. The app's wiring is checked as text.
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { deletionRefusal } from "../account-delete.js";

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

await check("the word must be DELETE", () => {
  assert.equal(
    deletionRefusal({ confirm: "delete", password: "x", anonymous: false }),
    "Type DELETE to confirm account deletion.",
  );
});

await check("an email account must type its password", () => {
  assert.equal(
    deletionRefusal({ confirm: "DELETE", password: "", anonymous: false }),
    "Enter your current password to delete your account.",
  );
});

await check("an anonymous account needs no password", () => {
  assert.equal(deletionRefusal({ confirm: "DELETE", password: "", anonymous: true }), null);
});

await check("an email account with the word and a password may ask the server", () => {
  assert.equal(deletionRefusal({ confirm: "DELETE", password: "pw", anonymous: false }), null);
});

await check("the word is checked before the password", () => {
  assert.equal(
    deletionRefusal({ confirm: "", password: "", anonymous: false }),
    "Type DELETE to confirm account deletion.",
  );
});

await check("the app asks this module before it deletes", async () => {
  const source = await readFile(new URL("../app.js", import.meta.url), "utf8");
  assert.match(source, /import \{ deletionRefusal \} from "\.\/account-delete\.js";/);
  assert.match(source, /const refusal = deletionRefusal\(\{/);
  assert.match(source, /anonymous: state\.user\.auth_method === "anonymous",/);
});

if (failures > 0) {
  console.error(`${failures} account-delete check(s) failed`);
  process.exitCode = 1;
}
