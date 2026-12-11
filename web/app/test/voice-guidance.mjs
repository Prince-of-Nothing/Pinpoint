/**
 * Unit checks for the spoken route prompts (web/app/voice-guidance.js).
 * Pure Node, no browser: `node web/app/test/voice-guidance.mjs`.
 */

import { readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const HERE = path.dirname(fileURLToPath(import.meta.url));
const APP_ROOT = path.resolve(HERE, "..");
const voice = await import(pathToFileURL(path.join(APP_ROOT, "voice-guidance.js")).href);

let failures = 0;
function check(condition, message, detail = "") {
  if (condition) {
    console.log(`PASS  ${message}`);
  } else {
    failures += 1;
    console.error(`FAIL  ${message}${detail ? ` — ${detail}` : ""}`);
  }
}

const TURN = "Turn right onto Strada Testului";
const base = { stepIndex: 0, nextText: TURN, offRoute: false, arrived: false };
const at = (distanceToNextM, extra = {}) => ({ ...base, distanceToNextM, ...extra });

function run(states) {
  let memory = voice.emptyVoiceMemory();
  return states.map((state) => {
    const result = voice.voicePrompts(state, memory);
    memory = result.memory;
    return result.phrases;
  });
}

// Bands: far 400 m, near 100 m, now 30 m.
{
  const [far, near, now, after] = run([at(500), at(380), at(90), at(20)]);
  check(far.length === 0, "nothing is said beyond 400 m");
  check(
    JSON.stringify(near) === JSON.stringify(["In 400 metres, turn right onto Strada Testului"]),
    "the 400 m band is announced with the instruction in lower case after the lead",
    JSON.stringify(near),
  );
  check(
    JSON.stringify(now) === JSON.stringify(["In 100 metres, turn right onto Strada Testului"]),
    "the 100 m band is announced once when reached",
    JSON.stringify(now),
  );
  check(
    JSON.stringify(after) === JSON.stringify([TURN]),
    "the 30 m band says the instruction with no lead",
    JSON.stringify(after),
  );
}

{
  const [, , again] = run([at(380), at(15), at(12)]);
  check(again.length === 0, "a band is not repeated while the user stays inside it");
}

{
  const [, jump] = run([at(500), at(20)]);
  check(
    JSON.stringify(jump) === JSON.stringify([TURN]),
    "a jump past several bands says only the nearest unspoken one",
    JSON.stringify(jump),
  );
}

{
  const [step0, step1] = run([at(350), { ...at(300), stepIndex: 1, nextText: "Turn left onto Bulevardul" }]);
  check(
    JSON.stringify(step0) === JSON.stringify(["In 400 metres, turn right onto Strada Testului"]),
    "the first manoeuvre is announced",
    JSON.stringify(step0),
  );
  check(
    JSON.stringify(step1) === JSON.stringify(["In 400 metres, turn left onto Bulevardul"]),
    "the next manoeuvre starts its own bands",
    JSON.stringify(step1),
  );
}

{
  const [a, b, c] = run([at(500, { offRoute: true }), at(500, { offRoute: true }), at(500)]);
  check(
    JSON.stringify(a) === JSON.stringify([voice.OFF_ROUTE_PROMPT]),
    "going off route is announced",
    JSON.stringify(a),
  );
  check(b.length === 0, "staying off route is not announced again");
  check(c.length === 0, "back on the route is silent");
  const [d] = run([at(500, { offRoute: true })]);
  check(d.length === 1, "a new departure from the route is announced again");
}

{
  const memory = voice.emptyVoiceMemory();
  const first = voice.voicePrompts({ ...base, arrived: true }, memory);
  check(
    JSON.stringify(first.phrases) === JSON.stringify([voice.ARRIVED_PROMPT]),
    "arrival is announced",
  );
  const second = voice.voicePrompts({ ...base, arrived: true }, first.memory);
  check(second.phrases.length === 0, "arrival is announced once");
}

check(
  JSON.stringify(voice.voicePrompts(null).phrases) === "[]",
  "no state means nothing to say",
);
check(
  JSON.stringify(voice.voicePrompts({ stepIndex: 0, distanceToNextM: Number.NaN, nextText: TURN }).phrases) === "[]",
  "a missing distance says nothing rather than guessing",
);

// createVoiceGuide: speaking follows the enabled flag, the memory does not.
{
  const spoken = [];
  const guide = voice.createVoiceGuide({ speak: (text) => spoken.push(text), enabled: false });
  guide.update(at(380));
  check(spoken.length === 0, "a disabled guide stays silent");
  guide.setEnabled(true);
  guide.update(at(380));
  check(spoken.length === 0, "turning voice on mid-route does not repeat a prompt already due");
  guide.update(at(90));
  check(
    spoken.length === 1 && spoken[0] === "In 100 metres, turn right onto Strada Testului",
    "an enabled guide speaks the next band",
    JSON.stringify(spoken),
  );
  guide.reset();
  guide.update(at(380));
  check(spoken.length === 2, "reset starts a new navigation, so bands are said again");
  check(guide.isEnabled() === true, "the guide reports whether speech is on");
}

// Structure: the module has no imports and makes no network requests.
const source = readFileSync(path.join(APP_ROOT, "voice-guidance.js"), "utf8");
check(!/^\s*import\s/m.test(source), "voice-guidance.js is self-contained (no imports)");
for (const needle of ["fetch(", "XMLHttpRequest", "WebSocket", "http://", "https://"]) {
  check(!source.includes(needle), `voice-guidance.js does not use ${needle}`);
}

if (failures > 0) {
  console.error(`\n${failures} voice guidance check(s) failed.`);
  process.exit(1);
}
console.log("\nVoice guidance checks passed.");
