// Browser check for the native MapLibre page (desktop map window and Android
// WebView share it). The app's loopback routes (/map/friends, /map/search,
// /map/route) are answered here, so the page logic runs without the app:
//   friends  the list from /map/friends appears on the map
//   search   a result opens and centres the map on the place
//   locate   the own dot appears and the locate button reports following
//   guide    a started route shows the next manoeuvre from the device position
//
// Run the static preview server first, then this check:
//   node web/map/serve.mjs 8090
//   PINPOINT_MAP_URL=http://127.0.0.1:8090/map/index.html node web/map/test/native-page.cjs
const assert = require("node:assert/strict");
const { chromium } = require("playwright");

const url = process.env.PINPOINT_MAP_URL || "http://127.0.0.1:8090/map/index.html";
const origin = new URL(url).origin;
const chromePath = process.env.PINPOINT_CHROME || undefined;
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

const FRIENDS = [
  {
    user_id: 5,
    user_name: "Ana",
    latitude: 47.0115,
    longitude: 28.8638,
    precision_level: "exact",
    updated_at: "2026-11-28T10:00:00Z",
    accuracy: 12,
  },
];
const PLACE = { short_name: "Chișinău", display_name: "Chișinău, Moldova", latitude: 47.0245, longitude: 28.8323 };
const ROUTE = {
  distance_m: 2900,
  duration_s: 600,
  points: [
    [47.0105, 28.8638],
    [47.015, 28.85],
    [47.0245, 28.8323],
  ],
  maneuvers: [
    { instruction: "Head north", distance_m: 500, duration_s: 60 },
    { instruction: "Turn right on Bulevardul Ștefan cel Mare", distance_m: 2400, duration_s: 540 },
  ],
};

(async () => {
  const browser = await chromium.launch({ executablePath: chromePath });
  const context = await browser.newContext({
    viewport: { width: 1280, height: 800 },
    permissions: ["geolocation"],
    geolocation: { latitude: 47.0105, longitude: 28.8638, accuracy: 8 },
  });
  await context.grantPermissions(["geolocation"], { origin });
  const page = await context.newPage();

  const errors = [];
  page.on("pageerror", (error) => errors.push(error.message));
  page.on("console", (message) => {
    if (message.type() === "error" && /Content Security Policy/.test(message.text())) errors.push(message.text());
  });

  await page.route("**/map/friends", (route) =>
    route.fulfill({ status: 200, contentType: "application/json", body: JSON.stringify(FRIENDS) }),
  );
  await page.route("**/map/search?**", (route) =>
    route.fulfill({
      status: 200,
      contentType: "application/json",
      body: JSON.stringify({ results: [{ ...PLACE, category: "place", place_type: "city", distance_m: null }] }),
    }),
  );
  await page.route("**/map/route?**", (route) =>
    route.fulfill({ status: 200, contentType: "application/json", body: JSON.stringify(ROUTE) }),
  );

  await page.goto(url, { waitUntil: "load" });
  await page.waitForFunction(() => window.__pinpointMapReady === true, null, { timeout: 30000 });

  // Friends: the list from /map/friends reaches the friends source.
  await page.waitForFunction(
    () => {
      const map = window.__pinpointPreview?.handle?.getMap();
      const source = map?.getSource("pinpoint-locations");
      return Boolean(source) && source.serialize().data.features.length === 1;
    },
    null,
    { timeout: 20000 },
  );

  // Search: a result centres the map on the place and closes the list.
  await page.fill("#search-input", "Chisinau");
  await page.press("#search-input", "Enter");
  await page.waitForSelector(".search-result", { timeout: 10000 });
  await page.click(".search-result");
  await page.waitForFunction(() => document.getElementById("search-results").hidden === true);
  await page.waitForFunction(
    ([lon, lat]) => {
      const center = window.__pinpointPreview.handle.getMap().getCenter();
      return Math.abs(center.lng - lon) < 0.002 && Math.abs(center.lat - lat) < 0.002;
    },
    [PLACE.longitude, PLACE.latitude],
    { timeout: 10000 },
  );

  // Locate: the dot appears and the button reports following.
  await page.click("#locate");
  await page.waitForFunction(() => document.getElementById("locate").getAttribute("aria-pressed") === "true");
  await page.waitForSelector(".pinpoint-self", { state: "attached", timeout: 15000 });

  // Guide: a started route names the next manoeuvre from the device position.
  await page.evaluate(async (route) => {
    const from = { lat: 47.0105, lon: 28.8638 };
    const to = { lat: 47.0245, lon: 28.8323 };
    const fresh = await window.__pinpointRoute.route({ from, to, profile: "auto" });
    window.__pinpointRoute.ui.setRoute(fresh, { from, to, profile: "auto" });
    return route;
  }, ROUTE);
  await page.locator(".pinpoint-route__button", { hasText: "Start" }).first().click();
  await page.waitForFunction(
    () => {
      const banner = document.getElementById("nav-guidance");
      return banner && !banner.hidden && /^(In |Destination in )/.test(banner.textContent);
    },
    null,
    { timeout: 15000 },
  );
  const headline = await page.textContent("#nav-guidance");

  assert.deepEqual(errors, [], `no page or CSP errors: ${errors.join(" | ")}`);

  // Android app: when the app already holds location permission the bridge says
  // so, and the dot appears without a tap on Locate. The camera stays where it
  // was. Without the bridge (a browser) nothing starts until the button is used.
  async function openWithBridge(allowed) {
    const fresh = await context.newPage();
    await fresh.route("**/map/friends", (route) =>
      route.fulfill({ status: 200, contentType: "application/json", body: "[]" }),
    );
    if (allowed !== null) {
      await fresh.addInitScript((value) => {
        window.PinpointBridge = { locationAllowed: () => value };
      }, allowed);
    }
    await fresh.goto(url, { waitUntil: "load" });
    await fresh.waitForFunction(() => window.__pinpointMapReady === true, null, { timeout: 30000 });
    return fresh;
  }

  const allowedPage = await openWithBridge(true);
  const before = await allowedPage.evaluate(() => window.__pinpointPreview.handle.getMap().getCenter().lng);
  await allowedPage.waitForSelector(".pinpoint-self", { state: "attached", timeout: 15000 });
  const after = await allowedPage.evaluate(() => window.__pinpointPreview.handle.getMap().getCenter().lng);
  assert.ok(Math.abs(after - before) < 0.001, "the automatic dot leaves the camera alone");
  assert.equal(
    await allowedPage.getAttribute("#locate", "aria-pressed"),
    "false",
    "the automatic dot does not switch camera follow on",
  );
  await allowedPage.close();

  for (const allowed of [false, null]) {
    const quiet = await openWithBridge(allowed);
    await sleep(2500);
    assert.equal(
      await quiet.locator(".pinpoint-self").count(),
      0,
      `no dot before Locate when the bridge says ${allowed === null ? "nothing" : "no"}`,
    );
    await quiet.close();
  }

  await browser.close();
  console.log(`PASS  native map page: friends, search, locate and guidance (${headline.trim()})`);
})().catch((error) => {
  console.error("FAIL  native map page:", String(error.message).split("\n")[0]);
  process.exit(1);
});
