// The offline map banner's state, run with no browser: the download is offered until the
// Moldova pack is installed, the installed pack can be removed, and a failed listing still
// offers the download. The app's wiring is checked as text.
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { DEFAULT_OFFLINE_STATUS, offlineBannerState } from "../offline-banner.js";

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

// Names the missing pattern only: assert.match would print the whole file on failure.
function contains(text, pattern, label) {
  if (!pattern.test(text)) throw new Error(`missing: ${label}`);
}

await check("no pack installed: the download is offered and nothing is removable", () => {
  assert.deepEqual(offlineBannerState([]), {
    installed: false,
    status: DEFAULT_OFFLINE_STATUS,
    showDownload: true,
    showRemove: false,
  });
});

await check("the Moldova pack installed: it says so and offers removal, not download", () => {
  assert.deepEqual(offlineBannerState([{ id: "moldova", name: "Moldova" }]), {
    installed: true,
    status: "Moldova is installed",
    showDownload: false,
    showRemove: true,
  });
});

await check("a pack without a name is named by its id", () => {
  assert.equal(offlineBannerState([{ id: "moldova" }]).status, "moldova is installed");
});

await check("another installed pack is shown when Moldova is not among them", () => {
  const state = offlineBannerState([{ id: "monaco", name: "Monaco" }]);
  assert.equal(state.installed, true);
  assert.equal(state.status, "Monaco is installed");
});

await check("a failed listing still offers the download, and the status is the default", () => {
  assert.deepEqual(offlineBannerState([], { listFailed: true }), {
    installed: false,
    status: DEFAULT_OFFLINE_STATUS,
    showDownload: true,
    showRemove: false,
  });
});

await check("the app shows the banner from this module and wires the remove control", async () => {
  const app = await readFile(new URL("../app.js", import.meta.url), "utf8");
  contains(app, /import \{ offlineBannerState \} from "\.\/offline-banner\.js";/, "the import");
  contains(app, /offlineBannerState\(await listPacks\(\)\)/, "the state from the listed packs");
  contains(app, /offlineBannerState\(\[\], \{ listFailed: true \}\)/, "the state when listing fails");
  contains(app, /\$\("offline-map-remove"\)\?\.addEventListener\("click", removeOfflineMap\);/, "the remove click");
  contains(app, /await deletePack\("moldova"\)/, "the delete call");
  contains(app, /location\.reload\(\);/, "the reload after removal");
});

await check("the page has the remove control, hidden until a pack is installed", async () => {
  const html = await readFile(new URL("../index.html", import.meta.url), "utf8");
  contains(html, /<button id="offline-map-remove" type="button" class="secondary" hidden>/, "the hidden remove button");
});

if (failures > 0) {
  console.error(`${failures} offline-banner check(s) failed`);
  process.exitCode = 1;
}
