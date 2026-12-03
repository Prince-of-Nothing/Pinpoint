// Emergency alert (SOS). Mirrors the native Emergency screen: the first tap only
// asks for confirmation, because an alert sends your location to the friends you share with.
//
// The app hands in what it owns (the DOM lookup, the API, the status line and a
// refresh). This module owns the confirm, manual-coordinates and send flow and the
// alert log, so it can be tested with fakes and no browser.

export const SOS_CONFIRM_MS = 15_000;

function sosLocationError(error) {
  if (error?.code === 1) return "Location permission is blocked for this site.";
  if (error?.code === 3) return "Finding your location took too long.";
  return error?.message || "Your location is unavailable.";
}

/** One fresh GPS fix straight from the browser; it does not need the map. */
function currentFix() {
  return new Promise((resolve, reject) => {
    if (!navigator.geolocation) {
      reject(new Error("This browser cannot share a location."));
      return;
    }
    navigator.geolocation.getCurrentPosition(
      (position) =>
        resolve({ lat: position.coords.latitude, lon: position.coords.longitude }),
      (error) => reject(new Error(sosLocationError(error))),
      { enableHighAccuracy: true, timeout: 10_000, maximumAge: 15_000 },
    );
  });
}

/**
 * @param {object} deps
 * @param {(id: string) => HTMLElement | null} deps.$ element lookup
 * @param {(el: HTMLElement, visible: boolean) => void} deps.show
 * @param {(path: string, options?: object) => Promise<any>} deps.api
 * @param {(text: string, isError?: boolean) => void} deps.setStatus the app's status line
 * @param {() => Promise<void>} deps.refresh reload the account data after a change
 * @param {(iso: string) => string} deps.fmtTime
 * @param {() => Promise<{lat: number, lon: number}>} [deps.locate] one GPS fix
 * @param {(tag: string) => HTMLElement} [deps.createElement]
 * @param {{setTimeout: Function, clearTimeout: Function}} [deps.timers]
 */
export function createSos({
  $,
  show,
  api,
  setStatus,
  refresh,
  fmtTime,
  locate = currentFix,
  createElement = (tag) => document.createElement(tag),
  timers = {
    setTimeout: (...args) => globalThis.setTimeout(...args),
    clearTimeout: (...args) => globalThis.clearTimeout(...args),
  },
}) {
  let confirmTimer = null;
  let busy = false;

  function sosStatus(text, isError = false) {
    const note = $("sos-status");
    if (!note) return;
    note.textContent = text || "";
    note.classList.toggle("error", isError);
  }

  /** Show or hide the "Send it now?" step; it also gives up on its own. */
  function setConfirming(on) {
    timers.clearTimeout(confirmTimer);
    confirmTimer = null;
    const start = $("sos-start");
    show($("sos-confirm"), on);
    if (start) {
      show(start, !on);
      start.setAttribute("aria-expanded", String(on));
    }
    if (on) {
      // Focus the question, not a button: a held Enter key must not repeat onto
      // the confirm button that has just appeared.
      $("sos-confirm-text")?.focus();
      confirmTimer = timers.setTimeout(() => {
        setConfirming(false);
        $("sos-start")?.focus();
      }, SOS_CONFIRM_MS);
    }
  }

  function setManual(on) {
    show($("sos-manual"), on);
    if (on) $("sos-lat")?.focus();
  }

  /** Back to the idle card; used on sign-out so nothing lingers. */
  function reset() {
    busy = false;
    setConfirming(false);
    setManual(false);
    sosStatus("");
    const list = $("sos-list");
    if (list) list.innerHTML = "";
    const count = $("sos-count");
    if (count) count.textContent = "0 open";
    const form = $("sos-manual");
    if (form) form.reset();
  }

  /** Ask "Send it now?" on the card. Nothing is sent by this. */
  function ask() {
    sosStatus("");
    setManual(false);
    setConfirming(true);
  }

  async function postEmergency(lat, lon) {
    await api("/api/v1/locations/emergency", {
      method: "POST",
      body: { latitude: lat, longitude: lon },
    });
    const time = new Date().toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
    sosStatus(`Emergency alert sent at ${time}. Only friends with an active share from you can see it.`);
    setStatus("Emergency alert sent.");
    setManual(false);
    await refresh();
  }

  async function send() {
    if (busy) return;
    busy = true;
    setConfirming(false);
    const sendButton = $("sos-send");
    if (sendButton) sendButton.disabled = true;
    sosStatus("Finding your location…");
    try {
      let fix;
      try {
        fix = await locate();
      } catch (error) {
        // No fix is not a reason to leave someone without a way to raise the alert.
        sosStatus(`${error.message} Enter your coordinates to send the alert anyway.`, true);
        setManual(true);
        return;
      }
      await postEmergency(fix.lat, fix.lon);
    } catch (error) {
      sosStatus(`The alert was not sent: ${error.message}`, true);
      setStatus(error.message, true);
    } finally {
      busy = false;
      if (sendButton) sendButton.disabled = false;
    }
  }

  async function sendManual(event) {
    event.preventDefault();
    if (busy) return;
    const lat = Number($("sos-lat").value);
    const lon = Number($("sos-lon").value);
    if (
      $("sos-lat").value.trim() === "" ||
      $("sos-lon").value.trim() === "" ||
      !Number.isFinite(lat) ||
      !Number.isFinite(lon) ||
      Math.abs(lat) > 90 ||
      Math.abs(lon) > 180
    ) {
      sosStatus("Enter a latitude from -90 to 90 and a longitude from -180 to 180.", true);
      return;
    }
    busy = true;
    try {
      await postEmergency(lat, lon);
    } catch (error) {
      sosStatus(`The alert was not sent: ${error.message}`, true);
      setStatus(error.message, true);
    } finally {
      busy = false;
    }
  }

  async function setResolved(id, resolved) {
    try {
      await api(`/api/v1/locations/emergency/${id}`, {
        method: "PATCH",
        body: { resolved },
      });
      await refresh();
    } catch (error) {
      sosStatus(error.message, true);
      setStatus(error.message, true);
    }
  }

  /** Draw the alert log. Alert text goes in through textContent only. */
  function render(items) {
    const list = $("sos-list");
    if (!list) return;
    list.innerHTML = "";
    const open = items.filter((alert) => !alert.resolved).length;
    const count = $("sos-count");
    if (count) count.textContent = `${open} open`;
    if (!items.length) {
      list.innerHTML = '<li class="muted small">No alerts sent.</li>';
      return;
    }
    for (const alert of items.slice(0, 10)) {
      const li = createElement("li");
      li.className = alert.resolved ? "sos-resolved" : "sos-open";
      const text = createElement("span");
      text.className = "person-text";
      const title = createElement("strong");
      title.textContent = alert.resolved ? "Resolved" : "Open";
      const meta = createElement("span");
      meta.className = "muted small";
      meta.textContent = `${fmtTime(alert.created_at)} · ${Number(alert.latitude).toFixed(4)}, ${Number(alert.longitude).toFixed(4)}`;
      text.append(title, meta);
      const toggle = createElement("button");
      toggle.type = "button";
      toggle.className = "secondary";
      toggle.textContent = alert.resolved ? "Reopen" : "Mark resolved";
      toggle.addEventListener("click", () => setResolved(alert.id, !alert.resolved));
      li.append(text, toggle);
      list.appendChild(li);
    }
  }

  /** Wire the card's own controls. The map's SOS button lives in the app. */
  function bind() {
    $("sos-start")?.addEventListener("click", ask);
    $("sos-cancel")?.addEventListener("click", () => {
      setConfirming(false);
      $("sos-start")?.focus();
    });
    $("sos-send")?.addEventListener("click", send);
    $("sos-manual")?.addEventListener("submit", sendManual);
    $("sos-manual-cancel")?.addEventListener("click", () => {
      setManual(false);
      sosStatus("");
      $("sos-start")?.focus();
    });
    $("sos-card")?.addEventListener("keydown", (event) => {
      if (event.key === "Escape" && !$("sos-confirm").classList.contains("hidden")) {
        event.preventDefault();
        setConfirming(false);
        $("sos-start")?.focus();
      }
    });
  }

  return { ask, bind, render, reset };
}
