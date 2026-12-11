/**
 * Spoken turn-by-turn prompts for the web route guidance.
 *
 * Pure functions plus a small factory. There is no DOM and no network access:
 * the host passes the state from `guide()` (guidance.js) and a `speak(text)`
 * function, so the prompt rules are tested in Node and the browser decides how
 * to speak (SpeechSynthesis in the web app and the WebView map page).
 *
 * Each manoeuvre is announced once per band as the user approaches it:
 * 400 m, 100 m, then "now". If a fix jumps past several bands, only the
 * nearest unspoken band is said. Off-route and arrival are announced once each.
 */

/** Distance bands, far to near. `lead` is the words before the instruction. */
export const VOICE_BANDS = Object.freeze([
  Object.freeze({ metres: 400, lead: "In 400 metres, " }),
  Object.freeze({ metres: 100, lead: "In 100 metres, " }),
  Object.freeze({ metres: 30, lead: "" }),
]);

export const OFF_ROUTE_PROMPT = "You are off the route. Recalculating.";
export const ARRIVED_PROMPT = "You have arrived.";

/** What the rules remember between fixes. Start a new navigation with this. */
export function emptyVoiceMemory() {
  return { spoken: [], offRoute: false, arrived: false };
}

function lowerFirst(text) {
  const value = String(text ?? "");
  return value.charAt(0).toLowerCase() + value.slice(1);
}

/**
 * Work out what to say for one guidance state.
 *
 * @param {object|null} state Result of `guide()`: `stepIndex`, `distanceToNextM`,
 *   `nextText`, `offRoute`, `arrived`.
 * @param {{spoken: string[], offRoute: boolean, arrived: boolean}} [memory]
 * @returns {{phrases: string[], memory: {spoken: string[], offRoute: boolean, arrived: boolean}}}
 */
export function voicePrompts(state, memory = emptyVoiceMemory()) {
  const spoken = new Set(Array.isArray(memory.spoken) ? memory.spoken : []);
  const phrases = [];
  if (!state) {
    return { phrases, memory: { spoken: [...spoken], offRoute: false, arrived: false } };
  }

  if (state.arrived) {
    if (!spoken.has("arrived")) {
      spoken.add("arrived");
      phrases.push(ARRIVED_PROMPT);
    }
    return { phrases, memory: { spoken: [...spoken], offRoute: false, arrived: true } };
  }

  if (state.offRoute) {
    if (!spoken.has("off")) {
      spoken.add("off");
      phrases.push(OFF_ROUTE_PROMPT);
    }
  } else {
    // Back on the line: the next time the user leaves it, say so again.
    spoken.delete("off");
  }

  const distance = Number(state.distanceToNextM);
  if (Number.isFinite(distance)) {
    const step = Number.isInteger(state.stepIndex) ? state.stepIndex : 0;
    let toSpeak = null;
    // Bands run far to near, so the last unspoken band reached is the nearest.
    for (const band of VOICE_BANDS) {
      if (distance > band.metres) continue;
      const key = `${step}:${band.metres}`;
      if (!spoken.has(key)) {
        spoken.add(key);
        toSpeak = band;
      }
    }
    if (toSpeak) {
      const instruction = String(state.nextText || "Continue");
      const words = toSpeak.lead ? lowerFirst(instruction) : instruction;
      phrases.push(`${toSpeak.lead}${words}`);
    }
  }

  return {
    phrases,
    memory: { spoken: [...spoken], offRoute: Boolean(state.offRoute), arrived: false },
  };
}

/**
 * A voice guide for one navigation at a time.
 *
 * `update` always tracks what has been passed, so turning speech on part-way
 * through a route does not repeat prompts that were already due. It speaks
 * only while enabled.
 *
 * @param {{speak?: (text: string) => void, enabled?: boolean}} [options]
 */
export function createVoiceGuide({ speak, enabled = false } = {}) {
  let on = Boolean(enabled);
  let memory = emptyVoiceMemory();
  return {
    isEnabled: () => on,
    setEnabled(value) {
      on = Boolean(value);
    },
    reset() {
      memory = emptyVoiceMemory();
    },
    /**
     * @param {object|null} state Guidance state from `guide()`.
     * @returns {string[]} The phrases due for this state, spoken or not.
     */
    update(state) {
      const result = voicePrompts(state, memory);
      memory = result.memory;
      if (on && typeof speak === "function") {
        for (const phrase of result.phrases) speak(phrase);
      }
      return result.phrases;
    },
  };
}
