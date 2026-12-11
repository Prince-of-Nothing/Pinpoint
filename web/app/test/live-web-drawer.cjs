// Live check for the web drawer: opening it, clicking inside it, Escape
// closing it (with focus back on the toggle), focus entering the narrow
// sheet, clicking the visible map (which should dismiss it), and the
// 1280/900/700 layouts.
const assert = require("node:assert/strict");
const { chromium } = require("playwright");

const base = process.env.PINPOINT_BASE_URL || "http://127.0.0.1:8080";

(async () => {
  const browser = await chromium.launch();
  const context = await browser.newContext({ viewport: { width: 1280, height: 720 } });
  const page = await context.newPage();
  await page.goto(base, { waitUntil: "networkidle" });

  await page.click("#register-toggle");
  await page.fill("#register-email", `live-drawer-${Date.now()}@example.invalid`);
  await page.fill("#register-name", "Live Drawer");
  await page.fill("#register-password", "Live-Drawer-2026!");
  await page.click('#register-form button[type="submit"]');
  await page.waitForSelector("#app-panel:not(.hidden)", { timeout: 15000 });

  const expanded = () => page.getAttribute("#drawer-toggle", "aria-expanded");
  const atDrawerEdge = (edge) =>
    page.evaluate((which) => {
      const selector =
        'a[href], button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';
      const drawer = document.getElementById("social-drawer");
      const items = [...drawer.querySelectorAll(selector)].filter(
        (el) => el.getClientRects().length > 0,
      );
      if (!items.length) return false;
      const target = which === "first" ? items[0] : items[items.length - 1];
      return document.activeElement === target;
    }, edge);

  if ((await expanded()) !== "true") await page.click("#drawer-toggle");
  assert.equal(await expanded(), "true", "drawer should open");

  await page.click("#social-drawer h2");
  assert.equal(await expanded(), "true", "a click inside the drawer keeps it open");

  await page.keyboard.press("Escape");
  assert.equal(await expanded(), "false", "Escape closes the drawer");
  assert.equal(
    await page.evaluate(() => document.activeElement?.id),
    "drawer-toggle",
    "Escape returns focus to the drawer toggle",
  );

  await page.click("#drawer-toggle");
  assert.equal(await expanded(), "true", "drawer reopens for the map click");
  assert.equal(
    await page.evaluate(() => document.activeElement?.id),
    "drawer-toggle",
    "the wide drawer leaves focus on the toggle",
  );
  await page.keyboard.press("Shift+Tab");
  assert.equal(
    await page.evaluate(() =>
      document.getElementById("social-drawer").contains(document.activeElement),
    ),
    false,
    "the wide drawer does not trap Tab",
  );

  // The wide panel is a left column, so the map point comes from the map's own bounds.
  const mapPoint = await page.evaluate(() => {
    const m = document.getElementById("map").getBoundingClientRect();
    return { x: Math.round(m.x + m.width * 0.4), y: Math.round(m.y + m.height * 0.6) };
  });
  await page.mouse.click(mapPoint.x, mapPoint.y);
  assert.equal(await expanded(), "false", "a click on the map closes the drawer");

  // The map click can open a place sheet (hiding the topbar); open the
  // drawer directly for the layout assertions.
  await page.evaluate(() => document.getElementById("drawer-toggle").click());
  await page.waitForTimeout(200);
  assert.equal(await expanded(), "true", "drawer reopens for the layout check");
  const wide = await page.evaluate(() => {
    const cs = getComputedStyle(document.getElementById("social-drawer"));
    return { position: cs.position, left: cs.left, right: cs.right, width: cs.width };
  });
  assert.equal(wide.position, "absolute", "wide drawer positioning");
  assert.equal(wide.left, "0px", "wide drawer sits on the left edge");
  assert.equal(wide.width, "380px", "wide drawer width");

  // Just below the side-panel breakpoint the drawer overlays the full-width
  // map instead of reserving a column.
  await page.setViewportSize({ width: 900, height: 720 });
  await page.waitForTimeout(300);
  const band = await page.evaluate(() => {
    const drawer = getComputedStyle(document.getElementById("social-drawer"));
    const map = getComputedStyle(document.getElementById("map"));
    return {
      position: drawer.position,
      left: drawer.left,
      right: drawer.right,
      width: drawer.width,
      bottom: drawer.bottom,
      mapWidth: map.width,
    };
  });
  assert.equal(band.position, "absolute", "900 px drawer positioning");
  assert.equal(band.left, "0px", "900 px drawer left edge");
  assert.equal(band.right, "0px", "900 px drawer right edge");
  assert.equal(band.width, "900px", "900 px drawer full width");
  assert.notEqual(band.bottom, "auto", "900 px drawer is bottom-anchored");
  assert.equal(band.mapWidth, "900px", "the map keeps the full width under the drawer");

  await page.keyboard.press("Escape");
  assert.equal(await expanded(), "false", "Escape closes the 900 px drawer");
  assert.equal(
    await page.evaluate(() => document.activeElement?.id),
    "drawer-toggle",
    "900 px Escape returns focus to the toggle",
  );
  // Focus is on the toggle, so Enter reopens without relying on the topbar
  // being pointer-clickable while a sheet may be open.
  await page.keyboard.press("Enter");
  assert.equal(await expanded(), "true", "drawer reopens at 900 px");
  assert.equal(
    await page.evaluate(() => document.activeElement?.id),
    "drawer-close",
    "narrow open moves focus into the drawer",
  );
  const stray = await page.evaluate(() => {
    const drawer = document.getElementById("social-drawer");
    const targets = [
      document.getElementById("search-input"),
      document.querySelector(".maplibregl-canvas"),
    ];
    for (const el of targets) {
      el?.focus();
      if (el && !drawer.contains(document.activeElement)) {
        return el.id || el.className;
      }
    }
    return "";
  });
  assert.equal(stray, "", "focus cannot land outside the open narrow drawer");
  assert.equal(await atDrawerEdge("first"), true, "focus starts on the first drawer control");
  await page.keyboard.press("Shift+Tab");
  assert.equal(await atDrawerEdge("last"), true, "Shift+Tab wraps to the last drawer control");
  await page.keyboard.press("Tab");
  assert.equal(await atDrawerEdge("first"), true, "Tab wraps to the first drawer control");

  // The inert map surface still dismisses the sheet. The sheet can reach
  // y≈85 at its 78vh maximum, so click above that.
  await page.mouse.click(10, 70);
  assert.equal(await expanded(), "false", "a map click still closes the narrow drawer");
  await page.waitForTimeout(250);
  await page.evaluate(() => document.getElementById("drawer-toggle").click());
  await page.waitForTimeout(200);
  assert.equal(await expanded(), "true", "drawer reopens for the 700 px layout");

  await page.setViewportSize({ width: 700, height: 720 });
  await page.waitForTimeout(300);
  const narrow = await page.evaluate(() => {
    const cs = getComputedStyle(document.getElementById("social-drawer"));
    return { position: cs.position, left: cs.left, right: cs.right, width: cs.width, bottom: cs.bottom };
  });
  assert.equal(narrow.position, "absolute", "narrow drawer positioning");
  assert.equal(narrow.left, "0px", "narrow drawer left edge");
  assert.equal(narrow.right, "0px", "narrow drawer right edge");
  assert.equal(narrow.width, "700px", "narrow drawer full width");
  assert.notEqual(narrow.bottom, "auto", "narrow drawer is bottom-anchored");

  await page.keyboard.press("Escape");
  assert.equal(await expanded(), "false", "Escape closes the narrow drawer");
  assert.equal(
    await page.evaluate(() => document.activeElement?.id),
    "drawer-toggle",
    "narrow Escape returns focus to the drawer toggle",
  );

  await browser.close();
  console.log("PASS  live web drawer open/inside/escape/map-click/focus/trap/inert/layout-1280-900-700");
})().catch((error) => {
  console.error(error);
  process.exit(1);
});
