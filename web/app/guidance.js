// Route guidance for the web client: where the user is along a planned route,
// which manoeuvre is next, whether they have drifted off it and whether they
// have arrived. Pure functions only (no DOM, no network), so they can be tested
// in Node. A route is `{ points: [[lat, lon], ...], steps: [{ text, distance_m }] }`
// as returned by `/map/route`; a fix is `{ lat, lon, accuracy }`.
//
// The server's steps carry no coordinates, so each manoeuvre is placed on the
// polyline by its share of the step lengths. That is accurate enough to say
// "in 300 m, turn right" and to advance the step as the user passes it.

import { distanceMeters } from "./services.js";

/** A fix this far from the line counts as off route. */
export const OFF_ROUTE_M = 60;
/** Consecutive off-route fixes before the route is recalculated. */
export const OFF_ROUTE_FIXES = 2;
/** A fix this close to the destination counts as arrived. */
export const ARRIVAL_M = 30;
/** Origin and destination this close are the same place: no route needed. */
export const SAME_PLACE_M = 25;
/** Fixes less accurate than this are too noisy to judge off-route on. */
const MAX_JUDGE_ACCURACY_M = 100;

function latLon(point) {
  if (Array.isArray(point)) return { lat: Number(point[0]), lon: Number(point[1]) };
  return { lat: Number(point?.lat), lon: Number(point?.lon) };
}

/** True when two points are within `SAME_PLACE_M` of each other. */
export function isSamePlace(a, b) {
  if (!a || !b) return false;
  return distanceMeters(latLon(a), latLon(b)) < SAME_PLACE_M;
}

/** Metres from the start to each polyline vertex. `cum[0]` is 0. */
export function cumulativeLengths(points) {
  const cum = [0];
  for (let i = 1; i < points.length; i += 1) {
    cum.push(cum[i - 1] + distanceMeters(latLon(points[i - 1]), latLon(points[i])));
  }
  return cum;
}

/**
 * The closest point on the polyline to `fix`. Returns the distance along the
 * route to that point (`alongM`) and the distance from the fix to it (`offM`).
 * Each segment is projected on a flat plane around the fix; at route scale the
 * error is well under a metre.
 */
export function projectOntoRoute(points, cum, fix) {
  const p = latLon(fix);
  const kx = Math.cos((p.lat * Math.PI) / 180);
  let best = { alongM: 0, offM: Number.POSITIVE_INFINITY, index: 0 };
  for (let i = 0; i + 1 < points.length; i += 1) {
    const a = latLon(points[i]);
    const b = latLon(points[i + 1]);
    const bx = (b.lon - a.lon) * kx;
    const by = b.lat - a.lat;
    const len2 = bx * bx + by * by;
    const ax = (p.lon - a.lon) * kx;
    const ay = p.lat - a.lat;
    const t = len2 > 0 ? Math.min(1, Math.max(0, (ax * bx + ay * by) / len2)) : 0;
    const closest = { lat: a.lat + by * t, lon: a.lon + (b.lon - a.lon) * t };
    const offM = distanceMeters(closest, p);
    if (offM < best.offM) {
      best = { alongM: cum[i] + distanceMeters(a, closest), offM, index: i };
    }
  }
  return best;
}

/**
 * Along-route distance at the end of each step, scaled so the last one is the
 * route length. Empty when there are no steps or no length to place them on.
 */
export function stepBoundaries(steps, totalM) {
  const lengths = (Array.isArray(steps) ? steps : []).map((s) =>
    Math.max(0, Number(s?.distance_m) || 0),
  );
  const sum = lengths.reduce((acc, value) => acc + value, 0);
  if (!lengths.length || sum <= 0 || !(totalM > 0)) return [];
  const scale = totalM / sum;
  let acc = 0;
  return lengths.map((length) => {
    acc += length * scale;
    return acc;
  });
}

/**
 * Where the user is on `route` right now.
 *
 * @param {object} args
 * @param {{points: Array, steps?: Array}} args.route
 * @param {{lat: number, lon: number, accuracy?: number}} args.fix
 * @param {{lat: number, lon: number}} args.destination
 * @param {{lat: number, lon: number}} [args.origin] where the route was planned from. The
 *   road network snaps both ends, so the line is anchored at the real start and end.
 * @param {{offCount?: number}} [args.previous] state from the last fix
 * @returns {{
 *   stepIndex: number, currentText: string, nextText: string,
 *   distanceToNextM: number, remainingM: number, offM: number,
 *   offCount: number, offRoute: boolean, arrived: boolean, stepChanged: boolean
 * }}
 */
export function guide({ route, fix, destination, origin = null, previous = {} }) {
  const points = Array.isArray(route?.points) ? route.points : [];
  const steps = Array.isArray(route?.steps) ? route.steps : [];
  // The snapped road line, with the planned start and end added at each side.
  const start = origin ? latLon(origin) : null;
  const end = destination ? latLon(destination) : null;
  const line = [...(start && points.length ? [start] : []), ...points, ...(end && points.length ? [end] : [])];
  const anchorM = start && points.length ? distanceMeters(start, latLon(points[0])) : 0;
  const cum = cumulativeLengths(line);
  const totalM = cum[cum.length - 1] || 0;
  const projection = projectOntoRoute(line, cum, fix);
  const roadM = cumulativeLengths(points);
  const boundaries = stepBoundaries(steps, roadM[roadM.length - 1] || 0).map((b) => b + anchorM);

  let stepIndex = 0;
  while (stepIndex < boundaries.length - 1 && projection.alongM >= boundaries[stepIndex]) {
    stepIndex += 1;
  }
  const remainingM = Math.max(0, totalM - projection.alongM);
  const distanceToNextM =
    boundaries.length > 0
      ? Math.max(0, (boundaries[stepIndex] ?? totalM) - projection.alongM)
      : remainingM;

  // A poor fix is not evidence of drifting; keep the count as it was.
  const accuracy = Number(fix?.accuracy);
  const judgeable = !(Number.isFinite(accuracy) && accuracy > MAX_JUDGE_ACCURACY_M);
  let offCount = Number(previous.offCount) || 0;
  if (judgeable) {
    offCount = projection.offM > OFF_ROUTE_M ? offCount + 1 : 0;
  }

  const toDestination = destination ? distanceMeters(latLon(fix), latLon(destination)) : remainingM;
  const arrived = toDestination <= ARRIVAL_M || remainingM <= ARRIVAL_M;

  return {
    stepIndex,
    currentText: String(steps[stepIndex]?.text || "Follow the route"),
    nextText:
      stepIndex + 1 < steps.length
        ? String(steps[stepIndex + 1]?.text || "Continue")
        : "Arrive at the destination",
    distanceToNextM,
    remainingM,
    offM: projection.offM,
    offCount,
    offRoute: offCount >= OFF_ROUTE_FIXES,
    arrived,
    stepChanged: previous.stepIndex !== undefined && previous.stepIndex !== stepIndex,
  };
}

const TRAVEL_MODE_NAMES = { driving: "Car", foot: "Walking", bike: "Cycling" };

/**
 * What the user sees when the server has no router for a travel mode. The
 * server answers MODE_UNAVAILABLE for a profile it was not set up with: walking
 * and cycling need their own routing instance, and the default one serves car.
 */
export function unavailableModeMessage(mode) {
  const name = TRAVEL_MODE_NAMES[mode];
  if (!name) return "Routing is not available on this server.";
  if (mode === "driving") return "Car routes are not available on this server right now.";
  return `${name} routes are not set up on this server. Choose Car, or ask the server owner to turn on ${name.toLowerCase()} routing.`;
}

/**
 * The OpenStreetMap editor opened at a place, so a person can fix its name,
 * address or opening hours in OpenStreetMap. Null when the place has no
 * usable coordinates.
 */
export function osmEditUrl(latitude, longitude, zoom = 18) {
  const lat = Number(latitude);
  const lon = Number(longitude);
  if (!Number.isFinite(lat) || !Number.isFinite(lon)) return null;
  return `https://www.openstreetmap.org/edit#map=${zoom}/${lat.toFixed(7)}/${lon.toFixed(7)}`;
}

/** A stop this far behind the current position, along the route, counts as passed. */
export const PASSED_STOP_SLACK_M = 30;

/**
 * The stops still ahead on a route, in travel order. A stop is passed when it
 * sits at least `PASSED_STOP_SLACK_M` behind the current position along the
 * route, so a re-route from here does not double back to it. With no route to
 * measure against, every stop is kept.
 *
 * @param {Array<[number, number]>} points Route points, [lat, lon].
 * @param {{lat: number, lon: number}} fix Current position.
 * @param {Array<{lat: number, lon: number}>} stops Stops in travel order.
 * @returns {Array<{lat: number, lon: number}>}
 */
export function remainingStops(points, fix, stops) {
  const list = Array.isArray(stops) ? stops : [];
  const line = Array.isArray(points) ? points : [];
  if (line.length < 2 || list.length === 0) return [...list];
  const cum = cumulativeLengths(line);
  const here = projectOntoRoute(line, cum, fix).alongM;
  return list.filter(
    (stop) => projectOntoRoute(line, cum, stop).alongM > here - PASSED_STOP_SLACK_M,
  );
}
