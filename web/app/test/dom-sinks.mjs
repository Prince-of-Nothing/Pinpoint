// DOM sink checks for the web client (SEC-50, issue #708).
//
// Every innerHTML assignment under web/app was read and classified in
// docs/security/web-dom-sinks.md. Each one builds markup only from constants,
// numbers, comparisons and escapeHtml(...) values, or assigns "". This check
// fails when a file gains or loses a sink, so a new one is reviewed before it
// lands, and the count below is updated together with the document.
import assert from "node:assert/strict";
import { readFile, readdir } from "node:fs/promises";
import path from "node:path";

const root = process.cwd();
const appDir = path.join(root, "web/app");

// Reviewed sink counts per file, relative to web/app.
const REVIEWED_SINKS = {
  "admin.js": 3,
  "admin/audit.js": 3,
  "admin/diagnostics.js": 3,
  "admin/overview.js": 1,
  "admin/users.js": 4,
  "app.js": 22,
  "nav.js": 17,
  "sos.js": 3,
};

// Assignments that parse markup: innerHTML (also +=), outerHTML and insertAdjacentHTML.
const SINK = /\binnerHTML\s*\+?=(?!=)|\bouterHTML\s*=(?!=)|\binsertAdjacentHTML\(/g;

async function listScripts(dir) {
  const out = [];
  for (const entry of await readdir(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      // Tests and vendored third-party code are not the client's own sinks.
      if (entry.name === "test" || entry.name === "vendor") continue;
      out.push(...(await listScripts(full)));
    } else if (entry.name.endsWith(".js")) {
      out.push(full);
    }
  }
  return out;
}

let passed = 0;
function check(name, fn) {
  try {
    fn();
    console.log(`PASS  ${name}`);
    passed += 1;
  } catch (error) {
    console.error(`FAIL  ${name}: ${error.message}`);
    process.exitCode = 1;
  }
}

const scripts = await listScripts(appDir);
const actual = {};
for (const file of scripts) {
  const source = await readFile(file, "utf8");
  const count = (source.match(SINK) || []).length;
  if (count > 0) actual[path.relative(appDir, file).split(path.sep).join("/")] = count;
}

check("every innerHTML sink in web/app is reviewed", () => {
  assert.deepEqual(
    Object.keys(actual).sort().map((k) => [k, actual[k]]),
    Object.keys(REVIEWED_SINKS).sort().map((k) => [k, REVIEWED_SINKS[k]]),
    "a sink was added, removed or moved: review it, then update REVIEWED_SINKS and docs/security/web-dom-sinks.md",
  );
});

check("escapeHtml neutralises a hostile display name", async () => {
  const source = await readFile(path.join(appDir, "app.js"), "utf8");
  const match = source.match(/function escapeHtml\(s\) \{[\s\S]*?\n\}/);
  assert.ok(match, "escapeHtml is defined in app.js");
  const escapeHtml = new Function(`${match[0]}; return escapeHtml;`)();
  const hostile = `<img src=x onerror="alert('x')"> & "quoted"`;
  const out = escapeHtml(hostile);
  assert.doesNotMatch(out, /[<>"']/);
  assert.equal(out, "&lt;img src=x onerror=&quot;alert(&#39;x&#39;)&quot;&gt; &amp; &quot;quoted&quot;");
});

check("friend rows set the name with textContent, not markup", async () => {
  const source = await readFile(path.join(appDir, "app.js"), "utf8");
  assert.match(source, /function personText\(name, status, handle = ""\) \{[\s\S]*?title\.textContent = name;/);
  assert.match(source, /function personAvatar\(name, hue\) \{[\s\S]*?avatar\.textContent = initials\(name\);/);
});

console.log(`DOM sink checks passed: ${passed}`);
