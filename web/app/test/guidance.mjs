// Route guidance logic (web/app/guidance.js), checked on a synthetic route:
// projection onto the line, the current and next manoeuvre, step advance,
// off-route counting (with poor fixes ignored), arrival and same-place checks.
import assert from "node:assert/strict";
import path from "node:path";
import { pathToFileURL } from "node:url";

const g = await import(pathToFileURL(path.resolve("web/app/guidance.js")).href);

// Along latitude 47.0 from lon 28.80 to 28.82: about 1519 m, two steps.
const route = {
  points: [
    [47.0, 28.8],
    [47.0, 28.81],
    [47.0, 28.82],
  ],
  steps: [
    { text: "Head east", distance_m: 700 },
    { text: "Turn right on Main", distance_m: 800 },
  ],
};
const destination = { lat: 47.0, lon: 28.82 };
// Metres per degree of longitude at 47 degrees: about 75.9 km.
const M_PER_LON = 75_930;

const cum = g.cumulativeLengths(route.points);
assert.equal(cum[0], 0, "the first vertex is at 0 m");
assert.ok(Math.abs(cum[2] - 0.02 * M_PER_LON) < 10, `route length ~1519 m, got ${cum[2]}`);

{
  const proj = g.projectOntoRoute(route.points, cum, { lat: 47.0, lon: 28.805 });
  assert.ok(proj.offM < 1, `a point on the line projects with ~0 m offset, got ${proj.offM}`);
  assert.ok(Math.abs(proj.alongM - 0.005 * M_PER_LON) < 10, `along ~380 m, got ${proj.alongM}`);
}

{
  const boundaries = g.stepBoundaries(route.steps, cum[2]);
  assert.equal(boundaries.length, 2);
  assert.ok(Math.abs(boundaries[1] - cum[2]) < 1e-6, "the last step ends at the route length");
  assert.deepEqual(g.stepBoundaries([], cum[2]), [], "no steps, no boundaries");
}

// Start of the route: first manoeuvre ahead, roughly 670 m away.
{
  const s = g.guide({ route, fix: { lat: 47.0, lon: 28.8005, accuracy: 5 }, destination });
  assert.equal(s.stepIndex, 0);
  assert.equal(s.currentText, "Head east");
  assert.equal(s.nextText, "Turn right on Main");
  assert.ok(Math.abs(s.distanceToNextM - 670) < 20, `distance to next ~670 m, got ${s.distanceToNextM}`);
  assert.equal(s.arrived, false);
  assert.equal(s.offRoute, false);
}

// Past the first manoeuvre: the step advances and the next one is arrival.
{
  const s = g.guide({
    route,
    fix: { lat: 47.0, lon: 28.8125, accuracy: 5 },
    destination,
    previous: { stepIndex: 0, offCount: 0 },
  });
  assert.equal(s.stepIndex, 1);
  assert.equal(s.currentText, "Turn right on Main");
  assert.equal(s.nextText, "Arrive at the destination");
  assert.equal(s.stepChanged, true, "passing a manoeuvre reports a step change");
}

// Off route: about 200 m north. One fix is not enough; two are.
{
  const off = { lat: 47.0018, lon: 28.805, accuracy: 8 };
  const first = g.guide({ route, fix: off, destination, previous: { offCount: 0 } });
  assert.ok(first.offM > 150 && first.offM < 250, `off by ~200 m, got ${first.offM}`);
  assert.equal(first.offCount, 1);
  assert.equal(first.offRoute, false, "one off-route fix does not recalculate");
  const second = g.guide({ route, fix: off, destination, previous: first });
  assert.equal(second.offCount, 2);
  assert.equal(second.offRoute, true, "two off-route fixes recalculate");
}

// A poor fix (accuracy 300 m) must not count towards off route.
{
  const noisy = { lat: 47.0018, lon: 28.805, accuracy: 300 };
  const s = g.guide({ route, fix: noisy, destination, previous: { offCount: 1 } });
  assert.equal(s.offCount, 1, "an inaccurate fix leaves the count alone");
  assert.equal(s.offRoute, false);
}

// The road network snaps the start: a fix at the planned origin, about 90 m
// before the first road point, is on route once the origin anchors the line.
{
  const planned = { lat: 47.0, lon: 28.79882 };
  const at = { lat: 47.0, lon: 28.79882, accuracy: 5 };
  const snapped = g.guide({ route, fix: at, destination, previous: { offCount: 1 } });
  assert.ok(snapped.offM > 60, `without the origin the start reads as off route, got ${snapped.offM}`);
  assert.equal(snapped.offRoute, true);
  const anchored = g.guide({ route, fix: at, destination, origin: planned, previous: { offCount: 1 } });
  assert.ok(anchored.offM < 2, `with the origin the start is on route, got ${anchored.offM}`);
  assert.equal(anchored.offRoute, false);
  assert.equal(anchored.stepIndex, 0);
  assert.ok(Math.abs(anchored.remainingM - (cum[2] + 90)) < 15, `remaining includes the anchor, got ${anchored.remainingM}`);
}

// Back on the line resets the count.
{
  const s = g.guide({
    route,
    fix: { lat: 47.0, lon: 28.806, accuracy: 5 },
    destination,
    previous: { offCount: 1 },
  });
  assert.equal(s.offCount, 0);
}

// Arrival: within 30 m of the destination, not 50 m short of it.
{
  const at = g.guide({ route, fix: { lat: 47.0, lon: 28.82, accuracy: 5 }, destination });
  assert.equal(at.arrived, true);
  const short = g.guide({ route, fix: { lat: 47.0, lon: 28.8193, accuracy: 5 }, destination });
  assert.equal(short.arrived, false, "50 m short is not arrived");
}

// A route without steps still reports distance and an honest default text.
{
  const s = g.guide({
    route: { points: route.points, steps: [] },
    fix: { lat: 47.0, lon: 28.8005, accuracy: 5 },
    destination,
  });
  assert.equal(s.currentText, "Follow the route");
  assert.equal(s.distanceToNextM, s.remainingM);
}

// Same place: 11 m apart counts; 111 m does not.
assert.equal(g.isSamePlace({ lat: 47.0, lon: 28.8 }, { lat: 47.0001, lon: 28.8 }), true);
assert.equal(g.isSamePlace({ lat: 47.0, lon: 28.8 }, { lat: 47.001, lon: 28.8 }), false);
assert.equal(g.isSamePlace(null, { lat: 47.0, lon: 28.8 }), false);

// A travel mode the server has no router for says what to do instead, in
// words a rider or walker understands (not the server's profile wording).
assert.match(g.unavailableModeMessage("foot"), /^Walking routes are not set up on this server\. Choose Car/);
assert.match(g.unavailableModeMessage("bike"), /^Cycling routes are not set up on this server/);
assert.match(g.unavailableModeMessage("driving"), /^Car routes are not available/);
assert.doesNotMatch(g.unavailableModeMessage("bike"), /profile|OSRM|PINPOINT_/);

// "Edit in OpenStreetMap" opens the editor at the place (zoom 18, 7 decimals), and
// a place without usable coordinates gets no link.
assert.equal(g.osmEditUrl(47.0105, 28.8638), "https://www.openstreetmap.org/edit#map=18/47.0105000/28.8638000");
assert.equal(g.osmEditUrl("47.5", "28.25", 16), "https://www.openstreetmap.org/edit#map=16/47.5000000/28.2500000");
assert.equal(g.osmEditUrl(Number.NaN, 28.8), null);
assert.equal(g.osmEditUrl(47.0, undefined), null);

// Stops already passed are dropped from a re-route; the rest keep their order.
{
  const pts = [
    [47.0, 28.8],
    [47.0, 28.81],
    [47.0, 28.82],
  ];
  const first = { lat: 47.0, lon: 28.805 }; // about a third of the way
  const second = { lat: 47.0, lon: 28.815 }; // about two thirds
  const past = { lat: 47.0, lon: 28.812 }; // beyond the first stop, before the second
  assert.deepEqual(g.remainingStops(pts, past, [first, second]), [second]);
  assert.deepEqual(g.remainingStops(pts, { lat: 47.0, lon: 28.8 }, [first, second]), [first, second]);
  assert.deepEqual(g.remainingStops(pts, { lat: 47.0, lon: 28.82 }, [first, second]), []);
  assert.deepEqual(g.remainingStops(pts, past, []), []);
  assert.deepEqual(g.remainingStops([], past, [first]), [first], "no route to measure against keeps every stop");
}

console.log("PASS  guidance: projection, steps, off-route, arrival, same-place, mode-unavailable, OSM edit and remaining-stop checks");
