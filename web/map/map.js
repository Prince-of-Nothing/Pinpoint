/**
 * Pinpoint shared map module.
 *
 * A small, dependency-light wrapper around MapLibre GL JS + PMTiles. It is the
 * foundation shared by the web app and the Android/desktop WebView map pages.
 * It has no imports from the rest of `web/app/`. By default it only requests
 * the local style, the local PMTiles fixture/pack and MapLibre's own worker;
 * `setStyle` lets the caller opt into a remote vector style.
 *
 * The caller must load `../vendor/maplibre-gl.css` in the page. The module
 * loads `../vendor/pmtiles.js` itself on first use.
 */

import * as maplibregl from "../vendor/maplibre-gl.js";

const PMTILES_SCRIPT_URL = new URL("../vendor/pmtiles.js", import.meta.url).href;
const LOCATION_SOURCE = "pinpoint-locations";
const LOCATION_LAYER = "pinpoint-locations-circles";
const ROUTE_SOURCE = "pinpoint-route";
const ROUTE_CASING_LAYER = "pinpoint-route-casing";
const ROUTE_LINE_LAYER = "pinpoint-route-line";

const PRECISION_COLORS = {
  exact: "#34d399",
  approximate: "#facc15",
  city_only: "#f87171",
  unknown: "#94a3b8",
};

const PRECISION_LABELS = {
  exact: "Exact location",
  approximate: "Approximate location",
  city_only: "City only",
  unknown: "Location",
};

/**
 * Route line colours for the casing and the line layer.
 */
const ROUTE_PAINT = {
  light: { casing: "#ffffff", line: "#a8641f" },
  dark: { casing: "#0b0f14", line: "#e3a458" },
};

/**
 * Paint overrides used by `setTheme`. Layer ids match `style.json`; unknown
 * ids are skipped so a replacement style can omit layers safely.
 */
const THEME_PAINT = {
  light: {
    background: ["background-color", "#f4f1ea"],
    landcover: ["fill-color", "#dbe9d4"],
    "landuse-green": ["fill-color", "#d7e7cf"],
    "landuse-urban": ["fill-color", "#e7e4de"],
    water: ["fill-color", "#a9d3e0"],
    waterway: ["line-color", "#8fc1d4"],
    "boundary-country": ["line-color", "#8b7aa8"],
    "boundary-region": ["line-color", "#a393bd"],
    rail: ["line-color", "#a9a39a"],
    "road-major-casing": ["line-color", "#c9c0b2"],
    "road-major": ["line-color", "#f3b562"],
    "road-medium": ["line-color", "#f7d9a8"],
    "road-minor": ["line-color", "#ffffff"],
    "road-path": ["line-color", "#c9b99f"],
  },
  dark: {
    background: ["background-color", "#11161d"],
    landcover: ["fill-color", "#1b2a24"],
    "landuse-green": ["fill-color", "#1e2c25"],
    "landuse-urban": ["fill-color", "#20272f"],
    water: ["fill-color", "#16384a"],
    waterway: ["line-color", "#245a70"],
    "boundary-country": ["line-color", "#7f6ba8"],
    "boundary-region": ["line-color", "#6d5b91"],
    rail: ["line-color", "#5a6069"],
    "road-major-casing": ["line-color", "#0b0f14"],
    "road-major": ["line-color", "#c77b3a"],
    "road-medium": ["line-color", "#b08b54"],
    "road-minor": ["line-color", "#4a515b"],
    "road-path": ["line-color", "#5b5145"],
  },
};

// Rules for the popup and the theme; see injectStyles for how they are applied.
const CLICK_TOLERANCE_PX = 8;

const MAP_RULES = [
  ".pinpoint-map { position: relative; background: #f4f1ea; --pinpoint-popup-bg: #ffffff; --pinpoint-popup-fg: #111827; --pinpoint-popup-muted: #667085; }",
  ".pinpoint-map--dark { background: #11161d; --pinpoint-popup-bg: #1b232e; --pinpoint-popup-fg: #f3f4f6; --pinpoint-popup-muted: #a6b0bf; }",
  ".pinpoint-map .maplibregl-canvas { outline: none; }",
  '.pinpoint-map .maplibregl-popup-content { background: var(--pinpoint-popup-bg); color: var(--pinpoint-popup-fg); border-radius: 10px; padding: 10px 12px; font: 13px/1.4 ui-sans-serif, system-ui, -apple-system, "Segoe UI", sans-serif; box-shadow: 0 10px 30px rgb(15 23 42 / 22%); }',
  ".pinpoint-map .maplibregl-popup-tip { border-top-color: var(--pinpoint-popup-bg); }",
  ".pinpoint-map .maplibregl-popup-close-button { color: var(--pinpoint-popup-muted); }",
  ".pinpoint-popup-content { display: flex; flex-direction: column; gap: 2px; }",
  ".pinpoint-popup-content strong { font-size: 13px; font-weight: 650; }",
  ".pinpoint-popup-content span { color: var(--pinpoint-popup-muted); font-size: 11px; }",
  ".pinpoint-self { display: flex; flex-direction: column; align-items: center; gap: 4px; pointer-events: none; }",
  ".pinpoint-self__dot { width: 14px; height: 14px; border-radius: 50%; background: #34d399; box-shadow: 0 0 0 4px rgb(52 211 153 / 25%), 0 0 0 1px #ffffff; }",
  ".pinpoint-self__label { font: 600 11px/1 ui-sans-serif, system-ui, sans-serif; color: #ffffff; background: rgb(17 24 39 / 85%); padding: 3px 6px; border-radius: 6px; }",
];

let pmtilesPromise = null;
let pmtilesProtocolReady = false;

/**
 * Load the vendored PMTiles browser build from this module's own directory.
 * `pmtiles.js` is an IIFE build that publishes `globalThis.pmtiles`; importing
 * it as an ES module would not expose that global, so a local script tag is
 * the reliable path and keeps the module usable from any static origin.
 */
function loadPmtilesApi() {
  if (globalThis.pmtiles?.Protocol) return Promise.resolve(globalThis.pmtiles);
  if (pmtilesPromise) return pmtilesPromise;

  pmtilesPromise = new Promise((resolve, reject) => {
    const script = document.createElement("script");
    script.src = PMTILES_SCRIPT_URL;
    script.async = true;
    script.onload = () => {
      if (globalThis.pmtiles?.Protocol) {
        resolve(globalThis.pmtiles);
      } else {
        pmtilesPromise = null;
        reject(new Error("pmtiles.js loaded but did not expose globalThis.pmtiles"));
      }
    };
    script.onerror = () => {
      pmtilesPromise = null;
      reject(new Error(`Failed to load PMTiles from ${PMTILES_SCRIPT_URL}`));
    };
    document.head.appendChild(script);
  });

  return pmtilesPromise;
}

function ensurePmtilesProtocol(pmtilesApi) {
  if (pmtilesProtocolReady) return;
  const protocol = new pmtilesApi.Protocol();
  maplibregl.addProtocol("pmtiles", protocol.tile);
  pmtilesProtocolReady = true;
}

/** Convert a caller-supplied PMTiles path into a `pmtiles://` source URL. */
function toProtocolUrl(url) {
  const raw = String(url ?? "").trim();
  if (!raw) throw new Error("createMap: pmtilesUrl is required");
  if (raw.startsWith("pmtiles://")) return raw;
  return `pmtiles://${raw.replace(/^\.\//, "")}`;
}

/**
 * Bind a parsed style's `pmtiles://` vector source(s) to `pmtilesUrl`.
 * Returns a copy so a caller's style object is never mutated.
 */
function bindPmtilesStyle(style, pmtilesUrl) {
  const protocolUrl = toProtocolUrl(pmtilesUrl);
  const sources = { ...(style?.sources ?? {}) };
  let bound = 0;

  for (const [key, source] of Object.entries(sources)) {
    if (source && typeof source.url === "string" && source.url.startsWith("pmtiles://")) {
      sources[key] = { ...source, url: protocolUrl };
      bound += 1;
    }
  }

  if (bound === 0) {
    throw new Error("Map style has no pmtiles:// vector source to bind");
  }

  return { ...style, sources };
}

/**
 * Fetch the style and bind its `pmtiles://` vector source(s) to `pmtilesUrl`.
 * The style is fetched relatively, so the same module works at `/map/`, at a
 * loopback WebView origin, or under an app sub-path.
 */
async function loadStyle(styleUrl, pmtilesUrl) {
  const response = await fetch(styleUrl);
  if (!response.ok) {
    throw new Error(`Failed to load map style ${styleUrl}: HTTP ${response.status}`);
  }

  return bindPmtilesStyle(await response.json(), pmtilesUrl);
}

let stylesInjected = false;

/**
 * Add the popup and theme rules once. They go in as a constructable stylesheet
 * (adoptedStyleSheets), which a `style-src 'self'` page CSP does not block; a
 * `<style>` element would be refused. Engines without constructable sheets keep
 * the MapLibre defaults, and the map still works.
 */
function injectStyles() {
  if (stylesInjected) return;
  stylesInjected = true;
  if (typeof CSSStyleSheet !== "function" || !("replaceSync" in CSSStyleSheet.prototype)) return;
  if (!Array.isArray(document.adoptedStyleSheets)) return;
  try {
    const sheet = new CSSStyleSheet();
    sheet.replaceSync(MAP_RULES.join("\n"));
    document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet];
  } catch {
    // The rules did not parse on this engine; the MapLibre defaults apply.
  }
}

function toGeoJSON(locations) {
  const features = [];

  for (const location of Array.isArray(locations) ? locations : []) {
    const latitude = Number(location?.latitude);
    const longitude = Number(location?.longitude);
    if (
      !Number.isFinite(latitude) ||
      !Number.isFinite(longitude) ||
      Math.abs(latitude) > 90 ||
      Math.abs(longitude) > 180
    ) {
      continue;
    }

    const precision = String(location?.precision_level ?? "unknown");

    features.push({
      type: "Feature",
      geometry: { type: "Point", coordinates: [longitude, latitude] },
      properties: {
        user_id: location?.user_id ?? null,
        user_name: String(location?.user_name ?? "Friend"),
        precision_level: precision,
        latitude,
        longitude,
      },
    });
  }

  return { type: "FeatureCollection", features };
}

/**
 * Convert route `[lat, lon]` points into a GeoJSON LineString feature.
 * Invalid or missing points are skipped; fewer than two valid points means no
 * drawable route.
 */
function toRouteGeoJSON(routeOrPoints) {
  const points = Array.isArray(routeOrPoints)
    ? routeOrPoints
    : Array.isArray(routeOrPoints?.points)
      ? routeOrPoints.points
      : [];
  const coordinates = [];

  for (const point of points) {
    if (!Array.isArray(point) || point.length < 2) continue;
    const lat = Number(point[0]);
    const lon = Number(point[1]);
    if (
      !Number.isFinite(lat) ||
      !Number.isFinite(lon) ||
      Math.abs(lat) > 90 ||
      Math.abs(lon) > 180
    ) {
      continue;
    }
    coordinates.push([lon, lat]);
  }

  if (coordinates.length < 2) return null;
  return {
    type: "Feature",
    properties: {},
    geometry: { type: "LineString", coordinates },
  };
}

function buildPopupContent(properties) {
  const root = document.createElement("div");
  root.className = "pinpoint-popup-content";

  const name = document.createElement("strong");
  name.textContent = properties.user_name || "Friend";

  const precision = String(properties.precision_level || "unknown");
  const latitude = Number(properties.latitude);
  const longitude = Number(properties.longitude);
  const meta = document.createElement("span");
  meta.textContent = `${PRECISION_LABELS[precision] ?? PRECISION_LABELS.unknown} · ${latitude.toFixed(4)}, ${longitude.toFixed(4)}`;

  root.append(name, meta);
  return root;
}

/**
 * Create a MapLibre map bound to a local PMTiles pack.
 *
 * @param {object} options
 * @param {HTMLElement|string} options.container Element or selector. It must
 *   have a non-zero height before the map is created.
 * @param {string} options.styleUrl Local MapLibre style URL. The style must
 *   contain at least one vector source whose `url` starts with `pmtiles://`.
 * @param {string} options.pmtilesUrl Local PMTiles path (absolute,
 *   root-relative or page-relative). The module derives the `pmtiles://` URL.
 * @param {[number, number]} [options.center] `[longitude, latitude]`.
 * @param {number} [options.zoom]
 * @param {(point: {lat: number, lon: number}) => void} [options.onLongPress]
 *   Called after a 550 ms press that did not move; the following click is
 *   suppressed.
 * @param {(handle: PinpointMap) => void} [options.onLoad] Called after the
 *   MapLibre `load` event and the first render.
 * @param {(error: Error) => void} [options.onError] Called for style/tile
 *   failures, including MapLibre's own `error` events.
 * @returns {PinpointMap}
 */
export function createMap({
  container,
  styleUrl,
  pmtilesUrl,
  center = [0, 0],
  zoom = 2,
  onLongPress,
  onLoad,
  onError,
} = {}) {
  if (!styleUrl) throw new Error("createMap: styleUrl is required");
  if (!pmtilesUrl) throw new Error("createMap: pmtilesUrl is required");

  const element =
    typeof container === "string" ? document.querySelector(container) : container;
  if (!element) throw new Error("createMap: container was not found");

  injectStyles();
  element.classList.add("pinpoint-map");

  const clickListeners = new Set();
  let map = null;
  let theme = "light";
  let loaded = false;
  let destroyed = false;
  let locationsRequested = false;
  let pendingLocations = toGeoJSON([]);
  let pendingRoute = null;
  let popup = null;
  let locationHandlersInstalled = false;
  let pressTimer = null;
  let pressStart = null;
  let longPressFired = false;
  // Where the pointer went down, and whether it has since moved past the click
  // tolerance: a drag that ends over a feature or the map must not also click.
  let pointerDownAt = null;
  let pointerMoved = false;

  let selfFix = null;
  let selfMarker = null;

  /** The device position: one labelled dot, placed once the map is loaded. */
  function setSelf(fix) {
    const lat = Number(fix?.lat ?? fix?.latitude);
    const lon = Number(fix?.lon ?? fix?.longitude);
    if (destroyed || !Number.isFinite(lat) || !Number.isFinite(lon)) return false;
    selfFix = { lat, lon, accuracy: Number(fix?.accuracy) || 0 };
    applySelf();
    return true;
  }

  function clearSelf() {
    selfFix = null;
    applySelf();
  }

  function getSelf() {
    return selfFix ? { ...selfFix } : null;
  }

  function applySelf() {
    if (destroyed || !loaded || !map) return;
    if (!selfFix) {
      selfMarker?.remove();
      selfMarker = null;
      return;
    }
    if (selfMarker) {
      selfMarker.setLngLat([selfFix.lon, selfFix.lat]);
      return;
    }
    const element = document.createElement("div");
    element.className = "pinpoint-self";
    const dot = document.createElement("span");
    dot.className = "pinpoint-self__dot";
    const label = document.createElement("span");
    label.className = "pinpoint-self__label";
    label.textContent = "You";
    element.append(dot, label);
    selfMarker = new maplibregl.Marker({ element, anchor: "center" })
      .setLngLat([selfFix.lon, selfFix.lat])
      .addTo(map);
  }

  const handle = {
    setSelf,
    clearSelf,
    getSelf,
    setLocations,
    onClick,
    setTheme,
    setStyle,
    drawRoute,
    clearRoute,
    destroy,
    resize,
    getMap,
  };

  element.dataset.theme = theme;

  function fail(error) {
    if (destroyed) return;
    if (typeof onError === "function") onError(error);
    else console.error("[pinpoint-map]", error);
  }

  function clearPress() {
    if (pressTimer !== null) {
      clearTimeout(pressTimer);
      pressTimer = null;
    }
    pressStart = null;
  }

  function startPress(event) {
    const down = event.point ?? { x: 0, y: 0 };
    pointerDownAt = { x: down.x, y: down.y };
    pointerMoved = false;
    if (destroyed || typeof onLongPress !== "function") return;
    const button = event.originalEvent?.button;
    if (button !== undefined && button !== 0) return;
    clearPress();
    longPressFired = false;
    const point = event.point ?? { x: 0, y: 0 };
    pressStart = { x: point.x, y: point.y, lngLat: event.lngLat };
    pressTimer = setTimeout(() => {
      pressTimer = null;
      if (destroyed || !pressStart) return;
      longPressFired = true;
      onLongPress({ lat: pressStart.lngLat.lat, lon: pressStart.lngLat.lng });
    }, 550);
  }

  function movePress(event) {
    const point = event.point ?? { x: 0, y: 0 };
    if (pointerDownAt && Math.hypot(point.x - pointerDownAt.x, point.y - pointerDownAt.y) > CLICK_TOLERANCE_PX) {
      pointerMoved = true;
    }
    if (!pressStart || pressTimer === null) return;
    if (Math.hypot(point.x - pressStart.x, point.y - pressStart.y) > 8) {
      clearPress();
    }
  }

  function endPress() {
    pointerDownAt = null;
    const fired = longPressFired;
    clearPress();
    if (fired) {
      // The click event follows the pointer up; keep both click handlers
      // quiet for that one event, then clear the flag even if none arrives.
      setTimeout(() => {
        longPressFired = false;
      }, 400);
    }
  }

  function preventContextMenu(event) {
    event.preventDefault();
  }

  function applyTheme() {
    if (!map) return;
    if (!map.isStyleLoaded()) {
      // A source or layer added after load (the friend pins) makes the style report "not
      // loaded" for a moment. Apply the theme once the map is idle, so the basemap never stays
      // light in dark mode.
      map.once("idle", applyTheme);
      return;
    }
    for (const [layerId, [property, value]] of Object.entries(THEME_PAINT[theme])) {
      if (map.getLayer(layerId)) map.setPaintProperty(layerId, property, value);
    }
    paintRoute();
  }

  function installLocationHandlers() {
    if (!map || locationHandlersInstalled) return;
    locationHandlersInstalled = true;

    map.on("click", LOCATION_LAYER, (event) => {
      if (longPressFired) return;
      if (pointerMoved) return;
      const feature = event.features?.[0];
      if (!feature) return;

      popup?.remove();
      popup = new maplibregl.Popup({ offset: 12, closeButton: true })
        .setLngLat(feature.geometry.coordinates)
        .setDOMContent(buildPopupContent(feature.properties ?? {}))
        .addTo(map);
    });

    map.on("mouseenter", LOCATION_LAYER, () => {
      map.getCanvas().style.cursor = "pointer";
    });
    map.on("mouseleave", LOCATION_LAYER, () => {
      map.getCanvas().style.cursor = "";
    });
  }

  function applyLocations() {
    if (!map || !loaded) return;

    if (map.getSource(LOCATION_SOURCE)) {
      map.getSource(LOCATION_SOURCE).setData(pendingLocations);
      return;
    }

    map.addSource(LOCATION_SOURCE, {
      type: "geojson",
      data: pendingLocations,
    });

    map.addLayer({
      id: LOCATION_LAYER,
      type: "circle",
      source: LOCATION_SOURCE,
      paint: {
        "circle-radius": ["interpolate", ["linear"], ["zoom"], 4, 4, 12, 7, 18, 9],
        "circle-color": [
          "match",
          ["get", "precision_level"],
          "exact",
          PRECISION_COLORS.exact,
          "approximate",
          PRECISION_COLORS.approximate,
          "city_only",
          PRECISION_COLORS.city_only,
          PRECISION_COLORS.unknown,
        ],
        "circle-stroke-color": "#ffffff",
        "circle-stroke-width": 2,
        "circle-opacity": 0.95,
      },
    });

    installLocationHandlers();
  }

  function paintRoute() {
    if (!map || !map.isStyleLoaded()) return;
    const colors = ROUTE_PAINT[theme];
    if (map.getLayer(ROUTE_CASING_LAYER)) {
      map.setPaintProperty(ROUTE_CASING_LAYER, "line-color", colors.casing);
    }
    if (map.getLayer(ROUTE_LINE_LAYER)) {
      map.setPaintProperty(ROUTE_LINE_LAYER, "line-color", colors.line);
    }
  }

  function applyRoute({ fit = true } = {}) {
    if (!map || !loaded || !pendingRoute) return;

    if (map.getSource(ROUTE_SOURCE)) {
      map.getSource(ROUTE_SOURCE).setData(pendingRoute);
    } else {
      map.addSource(ROUTE_SOURCE, { type: "geojson", data: pendingRoute });
      map.addLayer({
        id: ROUTE_CASING_LAYER,
        type: "line",
        source: ROUTE_SOURCE,
        layout: { "line-cap": "round", "line-join": "round" },
        paint: {
          "line-color": ROUTE_PAINT[theme].casing,
          "line-width": ["interpolate", ["linear"], ["zoom"], 6, 7, 14, 11],
          "line-opacity": 0.9,
        },
      });
      map.addLayer({
        id: ROUTE_LINE_LAYER,
        type: "line",
        source: ROUTE_SOURCE,
        layout: { "line-cap": "round", "line-join": "round" },
        paint: {
          "line-color": ROUTE_PAINT[theme].line,
          "line-width": ["interpolate", ["linear"], ["zoom"], 6, 4, 14, 6.5],
        },
      });
    }

    paintRoute();

    if (!fit) return;

    const bounds = new maplibregl.LngLatBounds();
    for (const coordinate of pendingRoute.geometry.coordinates) {
      bounds.extend(coordinate);
    }
    map.fitBounds(bounds, { padding: 48, maxZoom: 14, duration: 600 });
  }

  /**
   * Draw a local route line. Accepts the route UI shape (`points: [[lat, lon]]`)
   * or a plain list of points. Safe before the style has loaded: the latest
   * call is drawn on load. Returns `false` when there is no usable geometry.
   *
   * @param {object|Array<[number, number]>} routeOrPoints
   * @returns {boolean}
   */
  function drawRoute(routeOrPoints) {
    const feature = toRouteGeoJSON(routeOrPoints);
    if (!feature) return false;
    pendingRoute = feature;
    applyRoute();
    return true;
  }

  /** Remove the route line, casing and source. Safe to call repeatedly. */
  function clearRoute() {
    pendingRoute = null;
    if (!map || !loaded) return;
    for (const layer of [ROUTE_LINE_LAYER, ROUTE_CASING_LAYER]) {
      if (map.getLayer(layer)) map.removeLayer(layer);
    }
    if (map.getSource(ROUTE_SOURCE)) map.removeSource(ROUTE_SOURCE);
  }

  /**
   * Replace the friend markers. Invalid coordinates are skipped. Safe to call
   * before the style has loaded; the latest call wins.
   *
   * @param {Array<{user_id: number|string, user_name: string, latitude: number,
   *   longitude: number, precision_level: "exact"|"approximate"|"city_only"|string}>} locations
   * @returns {number} number of accepted locations
   */
  function setLocations(locations) {
    pendingLocations = toGeoJSON(locations);
    locationsRequested = true;
    applyLocations();
    return pendingLocations.features.length;
  }

  /**
   * Register a general map-click handler. Marker clicks also emit this event.
   *
   * @param {(position: {lat: number, lon: number}) => void} callback
   * @returns {() => void} unsubscribe function
   */
  function onClick(callback) {
    if (typeof callback !== "function") {
      throw new TypeError("onClick: callback must be a function");
    }
    clickListeners.add(callback);
    return () => clickListeners.delete(callback);
  }

  /**
   * Switch the map and page-level theme. Dark mode also recolours the known
   * style layers; a custom style whose layer ids differ keeps its own colours.
   *
   * @param {"light"|"dark"} next
   */
  function setTheme(next) {
    theme = next === "dark" ? "dark" : "light";
    element.dataset.theme = theme;
    element.classList.toggle("pinpoint-map--dark", theme === "dark");
    applyTheme();
  }

  function resize() {
    map?.resize();
  }

  function getMap() {
    return map;
  }

  /**
   * Switch the basemap style. Pass a style object or a URL; pass `pmtilesUrl`
   * as well to bind a local PMTiles style. Resolves once the new style loaded
   * and the pins and route line were re-added.
   *
   * @param {string|object} nextStyle Style URL or a pre-fetched style object.
   * @param {string|null} [nextPmtilesUrl]
   * @returns {Promise<void>}
   */
  function setStyle(nextStyle, nextPmtilesUrl = null) {
    if (!map || destroyed) return Promise.reject(new Error("Map is not ready."));
    if (!nextStyle) {
      return Promise.reject(new Error("setStyle: a style or style URL is required"));
    }

    return new Promise((resolve, reject) => {
      let settled = false;
      const finish = (error) => {
        if (settled) return;
        settled = true;
        map?.off("style.load", onStyleLoad);
        map?.off("error", onError);
        if (error) reject(error);
        else resolve();
      };
      const onStyleLoad = () => finish();
      const onError = (event) => {
        if (map?.isStyleLoaded()) return;
        finish(
          event?.error instanceof Error
            ? event.error
            : new Error(String(event?.error ?? event)),
        );
      };

      map.once("style.load", onStyleLoad);
      map.on("error", onError);

      (async () => {
        try {
          const style =
            nextStyle && typeof nextStyle === "object"
              ? nextPmtilesUrl
                ? bindPmtilesStyle(nextStyle, nextPmtilesUrl)
                : nextStyle
              : nextPmtilesUrl
                ? await loadStyle(String(nextStyle), nextPmtilesUrl)
                : nextStyle;
          if (destroyed || !map) {
            finish(new Error("Map was destroyed."));
            return;
          }
          // Diff mode drops the custom sources/layers and races rapid toggles.
          map.setStyle(style, { diff: false });
        } catch (error) {
          finish(error instanceof Error ? error : new Error(String(error)));
        }
      })();
    });
  }

  function destroy() {
    if (destroyed) return;
    destroyed = true;
    clickListeners.clear();
    clearPress();
    map?.getCanvas()?.removeEventListener("contextmenu", preventContextMenu);
    pendingRoute = null;
    popup?.remove();
    popup = null;
    selfMarker?.remove();
    selfMarker = null;
    map?.remove();
    map = null;
    loaded = false;
    element.classList.remove("pinpoint-map", "pinpoint-map--dark");
    delete element.dataset.theme;
  }

  async function initialize() {
    try {
      const pmtilesApi = await loadPmtilesApi();
      if (destroyed) return;

      ensurePmtilesProtocol(pmtilesApi);
      const style = await loadStyle(styleUrl, pmtilesUrl);
      if (destroyed) return;

      map = new maplibregl.Map({
        container: element,
        style,
        center,
        zoom,
        minZoom: 0,
        maxZoom: 18,
        attributionControl: false,
      });

      map.on("mousedown", startPress);
      map.on("touchstart", startPress);
      map.on("mousemove", movePress);
      map.on("touchmove", movePress);
      map.on("mouseup", endPress);
      map.on("touchend", endPress);
      map.on("dragstart", endPress);
      map.getCanvas().addEventListener("contextmenu", preventContextMenu);

      map.on("load", () => {
        if (destroyed || !map) return;
        loaded = true;
        applyTheme();
        if (locationsRequested) applyLocations();
        if (pendingRoute) applyRoute();
        // A device fix can arrive before the style loads; draw it now.
        applySelf();
        if (typeof onLoad === "function") onLoad(handle);
      });

      // A style switch keeps the map instance but drops its sources and
      // layers. Restore the overlays here so online and offline styles both
      // keep the pins and the route line.
      map.on("style.load", () => {
        if (destroyed || !map) return;
        loaded = true;
        applyTheme();
        if (locationsRequested) applyLocations();
        applyRoute({ fit: false });
      });

      map.on("click", (event) => {
        if (destroyed) return;
        if (longPressFired) return;
        if (pointerMoved) return;
        const position = { lat: event.lngLat.lat, lon: event.lngLat.lng };
        for (const callback of clickListeners) callback(position);
      });

      map.on("error", (event) => {
        fail(event?.error instanceof Error ? event.error : new Error(String(event?.error ?? event)));
      });
    } catch (error) {
      fail(error instanceof Error ? error : new Error(String(error)));
    }
  }

  setTheme("light");
  initialize();

  return handle;
}

/** @typedef {ReturnType<typeof createMap>} PinpointMap */
