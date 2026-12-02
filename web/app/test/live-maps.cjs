// Live check for the map promises in docs/goals/maps.md (A1 to A12), in headless
// Chromium against a running pinpoint-server:
//   A1  the "You" dot is visible and the map centres on it, nothing covers it
//   A2  the locate button follows: the dot moves with the device, a drag stops
//       camera follow but not the dot, a second press stops following
//   A5  a search result opens the place sheet and centres the map on it
//   A7  directions start from "My location" and draw a step list
//   A8  starting guidance shows the next manoeuvre
//   A9  a friend who shares with the viewer is labelled on the map, not covered
//   A10 no request leaves the origin while the offline basemap is in use
//   A11 the empty-state prompt does not cover the map centre
//   A12 no Content-Security-Policy violation is reported
const assert = require("node:assert/strict");
const { chromium } = require("playwright");

const base = process.env.PINPOINT_BASE_URL || "http://127.0.0.1:8080";
const chromePath = process.env.PINPOINT_CHROME || undefined;

// Chișinău centre, then a point about 550 m north (the follow test).
const HOME = { latitude: 47.0105, longitude: 28.8638 };
const MOVED = { latitude: 47.0155, longitude: 28.8638 };
// A friend about 110 m north of home.
const FRIEND = { latitude: 47.0115, longitude: 28.8638 };

const step = (name) => { if (process.env.PINPOINT_DEBUG) console.log("step:", name); };
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

async function dotState(page) {
  return page.evaluate(() => {
    const dot = document.querySelector(".pin-self .pin-dot");
    if (!dot) return null;
    const map = document.querySelector("#map").getBoundingClientRect();
    const r = dot.getBoundingClientRect();
    const cx = r.x + r.width / 2;
    const cy = r.y + r.height / 2;
    const top = document.elementFromPoint(cx, cy);
    return {
      cx,
      cy,
      distanceToCentre: Math.hypot(cx - (map.x + map.width / 2), cy - (map.y + map.height / 2)),
      coveredByDot: Boolean(top && top.closest(".pin-self")),
      topmost: top ? `${top.tagName.toLowerCase()}#${top.id}.${String(top.className)} in ${top.parentElement?.id || top.parentElement?.className} rect=${JSON.stringify(top.getBoundingClientRect())}` : null,
    };
  });
}

async function centreGap(page, selector) {
  return page.evaluate((sel) => {
    const el = document.querySelector(sel);
    if (!el) return null;
    const map = document.querySelector("#map").getBoundingClientRect();
    const r = el.getBoundingClientRect();
    return Math.hypot(
      r.x + r.width / 2 - (map.x + map.width / 2),
      r.y + r.height / 2 - (map.y + map.height / 2),
    );
  }, selector);
}

(async () => {
  const browser = await chromium.launch({ executablePath: chromePath });
  const context = await browser.newContext({
    viewport: { width: 1280, height: 800 },
    permissions: ["geolocation"],
    geolocation: HOME,
  });
  await context.grantPermissions(["geolocation"], { origin: base });
  const page = await context.newPage();
  global.__livePage = page;

  const externalRequests = [];
  const pageErrors = [];
  global.__pageErrors = pageErrors;
  page.on("request", (request) => {
    const url = request.url();
    if (!url.startsWith(base) && !url.startsWith("data:") && !url.startsWith("blob:")) {
      externalRequests.push(url);
    }
  });
  // Pack responses: which copy served the default basemap, and its status.
  const packResponses = [];
  page.on("response", (response) => {
    if (response.url().includes("/packs/moldova/moldova.pmtiles")) {
      packResponses.push({ status: response.status(), source: response.headers()["x-pinpoint-pack-source"] || null });
    }
  });
  page.on("pageerror", (error) => pageErrors.push(error.message));
  await page.addInitScript(() => {
    window.__cspViolations = [];
    document.addEventListener("securitypolicyviolation", (event) => {
      window.__cspViolations.push(`${event.violatedDirective} ${event.blockedURI}`);
    });
  });

  // Viewer A: an anonymous account, signed in on this page.
  await page.goto(base, { waitUntil: "networkidle" });
  await page.click("#anonymous");
  await page.waitForSelector("#recovery-panel:not(.hidden), #app-panel:not(.hidden)", { timeout: 15000 });
  if (await page.$("#recovery-panel:not(.hidden)")) {
    // The recovery code is a blocking step: the person confirms they stored it first.
    await page.check("#recovery-ack");
    await page.click("#recovery-dismiss");
  }
  await page.waitForSelector("#app-panel:not(.hidden)", { timeout: 15000 });
  await page.waitForSelector(".pin-self", { state: "attached", timeout: 15000 });
  await sleep(1500);

  step("A11: the empty-state prompt sits under the command bar and leaves the centre free.");
  // A14: with a Moldova copy kept on this server (PINPOINT_EXPECT_PACK=1), it is the
  // default basemap, served from disk with Range reads, and the empty prompt stays hidden.
  if (process.env.PINPOINT_EXPECT_PACK === "1") {
    await sleep(3000);
    const local = packResponses.filter((r) => r.source === "local");
    assert.ok(local.some((r) => r.status === 206), `the default basemap is read from the server copy (A14): ${JSON.stringify(packResponses)}`);
    const promptHidden = await page.evaluate(() => document.getElementById("map-empty-state")?.classList.contains("hidden") ?? true);
    assert.ok(promptHidden, "the empty-state prompt is hidden when a basemap is on the server (A14)");
  }

  // A11: the empty-state prompt sits under the command bar and leaves the centre free.
  const centreOwner = await page.evaluate(() => {
    const map = document.querySelector("#map").getBoundingClientRect();
    const top = document.elementFromPoint(map.x + map.width / 2, map.y + map.height / 2);
    return top ? top.closest(".map-empty-card") ? "empty-card" : "map" : null;
  });
  assert.notEqual(centreOwner, "empty-card", "the empty-state card must not cover the map centre (A11)");

  step("A1: the dot is visible, centred and uncovered after the automatic locate.");
  // A1: the dot is visible, centred and uncovered after the automatic locate.
  let dot = await dotState(page);
  assert.ok(dot, "the self dot exists after sign-in (A1)");
  assert.ok(dot.coveredByDot, `nothing covers the dot at its centre, topmost was ${dot.topmost} (A1)`);
  assert.ok(dot.distanceToCentre < 25, `the map centres on the dot, gap ${dot.distanceToCentre.toFixed(1)} px (A1)`);

  step("A2: the locate button starts following and the dot tracks the device.");
  // A2: the locate button starts following and the dot tracks the device.
  // Device fixes arrive asynchronously, so each step waits for the change.
  const centred = () =>
    page.waitForFunction(
      () => {
        const d = document.querySelector(".pin-self .pin-dot");
        if (!d) return false;
        const r = d.getBoundingClientRect();
        const m = document.querySelector("#map").getBoundingClientRect();
        return Math.hypot(r.x + r.width / 2 - (m.x + m.width / 2), r.y + r.height / 2 - (m.y + m.height / 2)) < 25;
      },
      null,
      { timeout: 15000 },
    );
  await page.click("#locate-button");
  step("after locate click");
  await page.waitForFunction(() => document.querySelector("#locate-button").getAttribute("aria-pressed") === "true");
  step("pressed true");
  await context.setGeolocation(MOVED);
  step("moved");
  // Let the new fix arrive and the camera settle, then check it is still centred.
  await sleep(1800);
  await centred();
  await sleep(600);
  const beforeDrag = await dotState(page);
  assert.ok(beforeDrag.coveredByDot, `nothing covers the followed dot at (${beforeDrag.cx.toFixed(0)}, ${beforeDrag.cy.toFixed(0)}), topmost was ${beforeDrag.topmost} (A2)`);

  // Drag the map away: camera follow stops, the dot stays live.
  // Start on open map, away from the dot and the controls. On desktop the
  // panel is a left column, so take the point from the map's own bounds.
  const mapBox = await page.evaluate(() => {
    const m = document.querySelector("#map").getBoundingClientRect();
    return { x: m.x, y: m.y, width: m.width, height: m.height };
  });
  const dragFrom = { x: Math.round(mapBox.x + mapBox.width * 0.18), y: Math.round(mapBox.y + mapBox.height * 0.62) };
  const under = await page.evaluate(({ x, y }) => {
    const el = document.elementFromPoint(x, y);
    return el ? `${el.tagName.toLowerCase()}.${el.className}` : null;
  }, dragFrom);
  assert.ok(/canvas|maplibregl/.test(under || ""), `the drag starts on the map, got ${under} (A2)`);
  await page.mouse.move(dragFrom.x, dragFrom.y);
  await page.mouse.down();
  await page.mouse.move(dragFrom.x + 140, dragFrom.y + 90, { steps: 12 });
  await page.mouse.up();
  await page.waitForFunction(() => document.querySelector("#locate-button").getAttribute("aria-pressed") === "false", null, {
    timeout: 5000,
  });
  const dragged = await dotState(page);
  await context.setGeolocation({ latitude: MOVED.latitude + 0.003, longitude: MOVED.longitude });
  await page.waitForFunction(
    (y0) => {
      const d = document.querySelector(".pin-self .pin-dot");
      return Boolean(d) && Math.abs(d.getBoundingClientRect().y - y0) > 40;
    },
    dragged.cy,
    { timeout: 15000 },
  );
  const afterDragMove = await dotState(page);
  assert.ok(
    Math.abs(afterDragMove.cy - dragged.cy) > 40,
    `the dot still moves after a drag (screen y ${dragged.cy.toFixed(0)} -> ${afterDragMove.cy.toFixed(0)}) (A2)`,
  );

  // A second press re-centres and follows again; a third press stops following.
  await page.click("#locate-button");
  await page.waitForFunction(() => document.querySelector("#locate-button").getAttribute("aria-pressed") === "true");
  await centred();
  await page.click("#locate-button");
  await page.waitForFunction(() => document.querySelector("#locate-button").getAttribute("aria-pressed") === "false");

  step("A5: search finds a place and the map centres on the chosen result.");
  // A5: search finds a place and the map centres on the chosen result.
  await page.click("#search-input");
  await page.type("#search-input", "Chisinau", { delay: 20 });
  await page.keyboard.press("Enter");
  await page.waitForSelector("#search-results button.result", { timeout: 15000 });
  await page.click("#search-results button.result");
  await page.waitForSelector("#place-sheet:not(.hidden)", { timeout: 5000 });
  await sleep(1800);
  const placeGap = await centreGap(page, ".pin-selected .pin-dot");
  assert.ok(placeGap !== null && placeGap < 25, `the map centres on the searched place, gap ${placeGap} px (A5)`);

  step("A7: directions start from the user's dot and list the steps.");
  // A7: directions start from the user's dot and list the steps.
  await page.click("#place-directions");
  await page.waitForSelector("#route-panel:not(.hidden)", { timeout: 5000 });
  await page.waitForFunction(() => document.querySelectorAll("#route-steps li").length > 0, null, { timeout: 20000 });
  const origin = await page.inputValue("#route-from");
  assert.equal(origin, "My location", `directions start from my location, got "${origin}" (A7)`);
  const summary = await page.textContent("#route-summary");
  assert.match(summary, /driving/, `a route summary is shown: ${summary} (A7)`);

  step("A8: guidance shows the next manoeuvre once started.");
  // A8: guidance shows the next manoeuvre once started.
  await page.click("#route-start");
  await page.waitForSelector("#nav-banner:not(.hidden)", { timeout: 5000 });
  await page.waitForFunction(() => /^(In |Destination in )/.test(document.querySelector("#nav-step")?.textContent || ""), null, {
    timeout: 10000,
  });
  const headline = await page.textContent("#nav-step");
  assert.match(headline, /^(In |Destination in )/, `guidance headline: ${headline} (A8)`);
  await page.click("#nav-exit");
  await page.waitForSelector("#nav-banner.hidden", { state: "attached", timeout: 5000 });

  step("A9: a friend who shares with the viewer appears on the map, uncovered.");
  // A9: a friend who shares with the viewer appears on the map, uncovered.
  const friend = await browser.newContext();
  const friendPage = await friend.request.post(`${base}/api/v1/auth/anonymous`, {
    data: {},
    headers: { Origin: base },
  });
  assert.ok(friendPage.ok(), `friend account created: ${friendPage.status()}`);
  const friendBody = await friendPage.json();
  const friendCsrf = friendBody.csrf_token;
  const friendName = friendBody.user.username;
  const viewerMe = await context.request.get(`${base}/api/v1/auth/me`);
  const viewerCsrf = viewerMe.headers()["x-csrf-token"];
  assert.ok(viewerCsrf, "viewer CSRF token is available (A9)");
  const requested = await context.request.post(`${base}/api/v1/friendships/`, {
    data: { receiver_username: friendName },
    headers: { Origin: base, "X-CSRF-Token": viewerCsrf },
  });
  assert.ok(requested.ok(), `friend request sent: ${requested.status()} (A9)`);
  const friendshipId = (await requested.json()).id;
  const accepted = await friend.request.post(`${base}/api/v1/friendships/${friendshipId}/respond`, {
    data: { action: "accept" },
    headers: { Origin: base, "X-CSRF-Token": friendCsrf },
  });
  assert.ok(accepted.ok(), `friend accepted: ${accepted.status()} (A9)`);
  const shared = await friend.request.post(`${base}/api/v1/locations/shares`, {
    data: { friendship_id: friendshipId, direction: "to_friend", precision_level: "exact", duration_hours: 0 },
    headers: { Origin: base, "X-CSRF-Token": friendCsrf },
  });
  assert.ok(shared.ok(), `share created: ${shared.status()} (A9)`);
  const published = await friend.request.post(`${base}/api/v1/locations/me`, {
    data: { ...FRIEND, accuracy: 15 },
    headers: { Origin: base, "X-CSRF-Token": friendCsrf },
  });
  assert.ok(published.ok(), `friend location published: ${published.status()} (A9)`);

  // Put the viewer back at home, where the friend shares from, before reloading.
  await context.setGeolocation(HOME);
  await page.reload({ waitUntil: "networkidle" });
  await page.waitForSelector("#app-panel:not(.hidden)", { timeout: 15000 });
  await page.waitForSelector(".pin-self", { state: "attached", timeout: 15000 });
  await page.waitForSelector(".friend-label", { timeout: 15000 });
  // The map may still be on the last place searched: centre on the viewer first.
  await page.click("#locate-button");
  await centred();
  await sleep(800);
  await page.click("#locate-button");
  await page.waitForFunction(() => document.querySelector("#locate-button").getAttribute("aria-pressed") === "false");
  await sleep(800);
  const friendLabel = await page.evaluate(() => {
    const label = document.querySelector(".friend-label");
    if (!label) return null;
    const map = document.querySelector("#map").getBoundingClientRect();
    const r = label.getBoundingClientRect();
    const top = document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2);
    return {
      text: label.textContent,
      rect: [Math.round(r.x), Math.round(r.y), Math.round(r.width), Math.round(r.height)],
      map: [Math.round(map.x), Math.round(map.y), Math.round(map.width), Math.round(map.height)],
      style: label.parentElement && label.parentElement.style.transform,
      topmost: (() => { const top = document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2); return top ? `${top.tagName}#${top.id}.${String(top.className)}` : null; })(),
      inView: r.x >= map.x && r.y >= map.y && r.right <= map.right && r.bottom <= map.bottom,
      // Covered means an overlay (card, strip, sheet) sits on it; the map canvas and pins do not.
      uncovered: Boolean(
        top &&
          (top.closest(".friend-label") ||
            top.closest(".pin-self") ||
            (top.closest("#map") && !top.closest(".map-empty-card, .live-strip, .nav-banner, .map-topbar, .map-attribution"))),
      ),
    };
  });
  assert.ok(friendLabel, "a friend label is on the map (A9)");
  const apiFriends = await (await context.request.get(`${base}/api/v1/locations/friends`)).json();
  assert.ok(friendLabel.inView, `the friend label is inside the map view (A9): ${JSON.stringify(friendLabel)} api=${JSON.stringify(apiFriends)}`);
  assert.ok(friendLabel.uncovered, `nothing covers the friend label (A9): ${JSON.stringify(friendLabel)}`);
  // Each chip names the friend in its aria-label (the visible text is initials and an age).
  const stripLabels = await page.$$eval("#live-strip-list .live-person", (els) => els.map((el) => el.getAttribute("aria-label")));
  assert.ok(stripLabels.some((label) => /Anonymous device/.test(label || "")), `the friend is in the Sharing with you strip (A9): ${stripLabels.join(" | ")}`);

  step("A10: the offline basemap sends no request off this origin.");
  // A10: the offline basemap sends no request off this origin.
  assert.deepEqual(externalRequests, [], `no external requests were made (A10): ${externalRequests.join(", ")}`);

  step("A12: no CSP violations were reported on the map page.");
  // A12: no CSP violations were reported on the map page.
  const violations = await page.evaluate(() => window.__cspViolations);
  assert.deepEqual(violations, [], `no Content-Security-Policy violations (A12): ${violations.join("; ")}`);
  assert.deepEqual(pageErrors, [], `no page errors: ${pageErrors.join("; ")}`);

  await friend.close();
  await browser.close();
  console.log("PASS  live maps: dot, follow, search, directions, guidance, friends, privacy and CSP (A1-A12)");
})().catch(async (error) => {
  console.error("FAIL  live maps:", String(error.message).split(String.fromCharCode(10))[0]);
  if (global.__pageErrors && global.__pageErrors.length) console.error("page errors:", global.__pageErrors.join(" | "));
  if (process.env.PINPOINT_SHOTS && global.__livePage) await global.__livePage.screenshot({ path: process.env.PINPOINT_SHOTS + "/live-fail.png" }).catch(() => {});
  process.exit(1);
});
