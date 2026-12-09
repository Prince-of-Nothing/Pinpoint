// Per-friend sharing controls: one sheet over /api/v1/locations/shares.
// Directional: this edits only what I share with the selected friend.

const $ = (id) => document.getElementById(id);

const PRECISION_LABELS = {
  exact: "Exact",
  approximate: "Approximate",
  city_only: "City only",
};

const PRECISION_RANK = { city_only: 0, approximate: 1, exact: 2 };

export function friendName(friendship, me) {
  if (!friendship) return "this friend";
  const name =
    friendship.requester_id === me ? friendship.receiver_name : friendship.requester_name;
  return name || `friendship #${friendship.id}`;
}

export function precisionLabel(level) {
  return PRECISION_LABELS[level] || String(level || "Unknown");
}

function expiryDate(share) {
  if (!share?.expires_at) return null;
  const date = new Date(share.expires_at);
  return Number.isNaN(date.getTime()) ? null : date;
}

function requestedExpiry(current, form, now = Date.now()) {
  if (form?.duration === "keep") return expiryDate(current);
  const hours = Number(form?.duration);
  if (!Number.isFinite(hours)) return undefined;
  if (hours <= 0) return null;
  const at = now instanceof Date ? now.getTime() : Number(now);
  return new Date(at + hours * 3_600_000);
}

export function shareStatus(share, now = Date.now()) {
  if (!share) return "paused";
  const expiry = expiryDate(share);
  const at = now instanceof Date ? now.getTime() : Number(now);
  if (expiry && expiry.getTime() <= at) return "expired";
  return share.is_active ? "active" : "paused";
}

export function expiryText(share, now = Date.now()) {
  if (!share?.expires_at) return "no expiry";
  const expiry = expiryDate(share);
  if (!expiry) return "expiry unknown";
  const at = now instanceof Date ? now.getTime() : Number(now);
  return `${expiry.getTime() <= at ? "expired" : "expires"} ${expiry.toLocaleString()}`;
}

/**
 * How many people can see my location right now: one per accepted friendship
 * that has an active, unexpired share of mine. The server shows a share only
 * while it is active, so paused, expired and friend-to-me shares do not count.
 */
export function visibleToCount(shares = [], friendships = [], now = Date.now()) {
  const accepted = new Set(
    (Array.isArray(friendships) ? friendships : [])
      .filter((f) => f && f.status === "accepted")
      .map((f) => f.id),
  );
  const people = new Set();
  for (const share of Array.isArray(shares) ? shares : []) {
    if (!share || share.direction === "from_friend") continue;
    if (!accepted.has(share.friendship_id)) continue;
    if (shareStatus(share, now) !== "active") continue;
    people.add(share.friendship_id);
  }
  return people.size;
}

/** The quiet sharing line, or "" when no one can see my location. */
export function visibleToText(count) {
  if (!count) return "";
  return count === 1
    ? "1 person can see your location now."
    : `${count} people can see your location now.`;
}

/** Age of a friend's last published location, e.g. "5m ago" or "2d ago". */
export function freshnessText(iso, now = Date.now()) {
  const at = new Date(iso).getTime();
  if (Number.isNaN(at)) return "unknown";
  const current = now instanceof Date ? now.getTime() : Number(now);
  const minutes = Math.max(0, Math.round((current - at) / 60_000));
  if (minutes < 1) return "just now";
  if (minutes < 60) return `${minutes}m ago`;
  const hours = Math.round(minutes / 60);
  if (hours < 24) return `${hours}h ago`;
  return `${Math.round(hours / 24)}d ago`;
}

/** One or two initials for an avatar: "Bogdan Friend" → "BF", "bright-badger-2" → "BB". */
export function initials(name) {
  const words = String(name || "")
    .replace(/^@/, "")
    .split(/[\s._-]+/)
    .filter((word) => /\p{L}/u.test(word));
  if (!words.length) return "?";
  const first = Array.from(words[0])[0];
  const last = words.length > 1 ? Array.from(words[words.length - 1])[0] : "";
  return (first + last).toLocaleUpperCase();
}

/** A stable avatar hue (0-359) per user id, so a friend keeps one colour. */
export function avatarHue(seed) {
  let hash = 0;
  for (const char of String(seed ?? "")) hash = (hash * 31 + char.codePointAt(0)) >>> 0;
  return hash % 360;
}

/**
 * What a friends-list row shows: a person with a status, not a raw
 * "requester → receiver" pair. Friendships carry usernames only; a visible
 * location adds the display name and how fresh it is.
 */
export function friendRowModel(friendship, me, locations = [], now = Date.now()) {
  const friendId =
    friendship.requester_id === me ? friendship.receiver_id : friendship.requester_id;
  const handle = friendName(friendship, me);
  const location = locations.find((loc) => loc.user_id === friendId) || null;
  const kind =
    friendship.status === "accepted"
      ? "friend"
      : friendship.status === "rejected"
        ? "rejected"
        : friendship.receiver_id === me
          ? "incoming"
          : "outgoing";
  const status = {
    incoming: "Wants to be friends",
    outgoing: "Request sent",
    rejected: "Declined",
    friend: location
      ? `Sharing their location, updated ${freshnessText(location.updated_at, now)}`
      : "Friends",
  }[kind];
  const name = location?.user_name || handle;
  return {
    friendId,
    kind,
    name,
    handle: name === handle ? "" : `@${handle}`,
    status,
    location,
    initials: initials(name),
    hue: avatarHue(friendId),
  };
}

/**
 * How many friend requests are waiting for me to answer. Only a pending
 * request addressed to me counts: my outgoing requests and accepted friends do not.
 */
export function incomingRequestCount(friendships = [], me) {
  return friendships.filter((f) => f.status === "pending" && f.receiver_id === me).length;
}

/** A location counts as live for 15 minutes after its last update. */
export const LIVE_WINDOW_MS = 15 * 60_000;

export function isLive(iso, now = Date.now()) {
  const at = new Date(iso).getTime();
  if (Number.isNaN(at)) return false;
  const current = now instanceof Date ? now.getTime() : Number(now);
  return current - at <= LIVE_WINDOW_MS;
}

/** Short age for the live strip: "now", "5 min", "3 h", "2 d". */
export function compactAge(iso, now = Date.now()) {
  const at = new Date(iso).getTime();
  if (Number.isNaN(at)) return "";
  const current = now instanceof Date ? now.getTime() : Number(now);
  const minutes = Math.max(0, Math.round((current - at) / 60_000));
  if (minutes < 1) return "now";
  if (minutes < 60) return `${minutes} min`;
  const hours = Math.round(minutes / 60);
  if (hours < 24) return `${hours} h`;
  return `${Math.round(hours / 24)} d`;
}

/**
 * The "Sharing with you" strip: one entry per friend whose location I can
 * see, freshest first. `pulse` marks an entry whose location changed since
 * the last render, so its ring can draw attention once.
 */
export function liveStripModel(locations = [], previous = new Map(), now = Date.now()) {
  return [...locations]
    .filter((loc) => loc && loc.user_id != null)
    .sort((a, b) => new Date(b.updated_at) - new Date(a.updated_at))
    .map((loc) => {
      const name = loc.user_name || "Friend";
      const seen = previous.get(loc.user_id);
      return {
        userId: loc.user_id,
        name,
        initials: initials(name),
        hue: avatarHue(loc.user_id),
        live: isLive(loc.updated_at, now),
        age: compactAge(loc.updated_at, now),
        pulse: seen !== undefined && seen !== loc.updated_at,
        location: loc,
      };
    });
}

/** True when the requested form grants more than the stored share. */
export function shareWidens(current, form, now = Date.now()) {
  if (!current) return false;
  const currentRank = PRECISION_RANK[current.precision_level] ?? PRECISION_RANK.exact;
  const requestedRank = PRECISION_RANK[form?.precision] ?? currentRank;
  if (requestedRank > currentRank) return true;
  const stored = expiryDate(current);
  if (!stored) return false;
  const requested = requestedExpiry(current, form, now);
  if (requested === undefined) return false;
  if (requested === null) return true;
  return requested.getTime() > stored.getTime();
}

/**
 * The PATCH/POST body for the sheet form. Pausing sends only `is_active`, so
 * precision and expiry are never rewritten by a pause; a null result means
 * there is nothing to send.
 */
export function shareRequestBody(current, form) {
  if (!form?.enabled) {
    if (!current || shareStatus(current) === "expired") return null;
    return { is_active: false };
  }
  const body = {
    friendship_id: form.friendshipId,
    direction: current?.direction || "to_friend",
    precision_level: form.precision,
    is_active: true,
  };
  const label = String(form.label ?? "").trim();
  if (label) body.label = label;
  else if (current?.label) body.label = "";
  if (form.duration === "keep") {
    if (current?.expires_at) body.expires_at = current.expires_at;
    else body.duration_hours = 0;
  } else {
    body.duration_hours = Number(form.duration);
  }
  return body;
}

export function shareRowModel(share, now = Date.now()) {
  const status = shareStatus(share, now);
  return {
    isGrant: Boolean(share) && share.direction !== "from_friend",
    status,
    precision: precisionLabel(share?.precision_level),
    label: String(share?.label ?? "").trim(),
    expiry: expiryText(share, now),
    canPauseResume: status !== "expired",
    canShareAgain: status === "expired",
  };
}

const PRECISION_PHRASE = {
  exact: "your exact location",
  approximate: "your approximate location",
  city_only: "your city",
};

function shortWhen(date) {
  return date.toLocaleString([], { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" });
}

/** One plain sentence for a share I grant, e.g. "Weekend: sharing your exact location until 27 Nov, 01:40". */
export function shareSentence(share, now = Date.now()) {
  const status = shareStatus(share, now);
  const expiry = expiryDate(share);
  const what = PRECISION_PHRASE[share?.precision_level] || "your location";
  let text;
  if (status === "expired") {
    text = expiry ? `Ended ${shortWhen(expiry)}` : "Ended";
  } else {
    const until = expiry ? ` until ${shortWhen(expiry)}` : " with no end time";
    text = `${status === "active" ? "Sharing" : "Paused, would share"} ${what}${until}`;
  }
  const label = String(share?.label ?? "").trim();
  return label ? `${label}: ${text.charAt(0).toLowerCase()}${text.slice(1)}` : text;
}

/** A share's precision as a phrase: "Exact location", "Approximate location" or "City only". */
function precisionPhrase(level) {
  return { exact: "Exact location", approximate: "Approximate location", city_only: "City only" }[level] || "Location";
}

/** A friend's visible location as a sentence, e.g. "Exact location, updated 5m ago". */
export function locationSentence(location, now = Date.now()) {
  return `${precisionPhrase(location?.precision_level)}, updated ${freshnessText(location?.updated_at, now)}`;
}

/** How long a friend's share still has to run: "45 min left", "3 h left" or "2 days left". */
export function timeLeftText(expiresAt, now = Date.now()) {
  if (!expiresAt) return "until they turn it off";
  const current = now instanceof Date ? now.getTime() : Number(now);
  const ms = new Date(expiresAt).getTime() - current;
  if (!(ms > 0)) return "ending now";
  const minutes = Math.round(ms / 60_000);
  if (minutes < 60) return `${minutes} min left`;
  const hours = Math.round(minutes / 60);
  if (hours < 48) return `${hours} h left`;
  return `${Math.round(hours / 24)} days left`;
}

/** A sharing friend's row text in Live now, e.g. "Approximate location · 45 min left". */
export function liveNowSentence(location, now = Date.now()) {
  return `${precisionPhrase(location?.precision_level)} · ${timeLeftText(location?.expires_at, now)}`;
}

export function initSharing({ api, setStatus, getUser, onChanged }) {
  const sheet = $("share-sheet");
  let friendship = null;
  let current = null;

  function selectedExpiry() {
    const value = $("share-duration").value;
    if (value === "keep") return expiryDate(current);
    const hours = Number(value);
    return hours > 0 ? new Date(Date.now() + hours * 3_600_000) : null;
  }

  function summary() {
    if (!friendship) return "";
    const until = selectedExpiry();
    const label = $("share-label").value.trim();
    const prefix = label ? `${label} · ` : "";
    return `${prefix}${precisionLabel($("share-precision").value)} location · ${friendName(
      friendship,
      getUser?.()?.id,
    )} · ${until ? `until ${until.toLocaleString()}` : "no expiry"}`;
  }

  function confirmText() {
    const until = selectedExpiry();
    const precision = precisionLabel($("share-precision").value).toLowerCase();
    const friend = friendName(friendship, getUser?.()?.id);
    return until
      ? `Share ${precision} location with ${friend} until ${until.toLocaleString()}?`
      : `Share ${precision} location with ${friend} until you turn it off?`;
  }

  function refreshSummary() {
    $("share-summary").textContent = summary();
  }

  function syncDuration() {
    const select = $("share-duration");
    select.querySelector('option[value="keep"]')?.remove();
    const expiry = expiryDate(current);
    const status = shareStatus(current);
    // The server rejects an expiry beyond seven days; a legacy share with a
    // longer one must not offer "Keep current" and fail on save.
    const withinMax = expiry && expiry.getTime() <= Date.now() + 7 * 86_400_000;
    if (withinMax && status !== "expired") {
      const keep = document.createElement("option");
      keep.value = "keep";
      keep.textContent = `Keep current (until ${expiry.toLocaleString()})`;
      select.insertBefore(keep, select.firstChild);
      select.value = "keep";
    } else {
      select.value = !current || expiry || status === "expired" ? "24" : "0";
    }
  }

  async function open(f) {
    friendship = f;
    current = null;
    const me = getUser?.()?.id;
    const isOutgoing = f.requester_id === me;
    $("share-title").textContent = `Share with ${friendName(f, me)}`;
    $("share-subtitle").textContent = isOutgoing
      ? "You decide exactly what this friend can see."
      : "They control what they share with you. You control what you share back.";
    $("share-incoming").textContent =
      "What they share with you is controlled by them and appears on the map only while active.";
    try {
      const shares = await api("/api/v1/locations/shares");
      current =
        (Array.isArray(shares) ? shares : []).find(
          (s) =>
            s.friendship_id === f.id &&
            (s.direction === "to_friend" || s.direction === "mutual"),
        ) || null;
      $("share-enabled").checked = shareStatus(current) === "active";
      $("share-precision").value = current?.precision_level || "exact";
      $("share-label").value = current?.label || "";
      syncDuration();
      $("share-revoke").classList.toggle("hidden", !current);
      sheet.classList.remove("hidden");
      $("place-sheet").classList.add("hidden");
      $("route-panel").classList.add("hidden");
      refreshSummary();
      // The sheet replaced the drawer on narrow screens; take focus with it.
      $("share-enabled")?.focus();
    } catch (err) {
      setStatus(err.message, true);
    }
  }

  async function save() {
    if (!friendship) return;
    const form = {
      friendshipId: friendship.id,
      enabled: $("share-enabled").checked,
      precision: $("share-precision").value,
      label: $("share-label").value,
      duration: $("share-duration").value,
    };
    const body = shareRequestBody(current, form);
    if (!body) {
      setStatus("Nothing was shared.");
      close();
      return;
    }
    const granting = body.is_active === true && (!current || shareStatus(current) !== "active");
    const widening = body.is_active === true && shareWidens(current, form);
    if ((granting || widening) && !window.confirm(confirmText())) return;

    try {
      if (current) {
        await api(`/api/v1/locations/shares/${current.id}`, { method: "PATCH", body });
        setStatus(body.is_active ? "Sharing updated." : "Sharing paused.");
      } else {
        await api("/api/v1/locations/shares", { method: "POST", body });
        setStatus("Sharing started.");
      }
      await onChanged?.();
      close();
    } catch (err) {
      setStatus(err.message, true);
    }
  }

  async function revoke() {
    if (!current) {
      close();
      return;
    }
    // Stopping is one tap on "Stop sharing", so ask first, as saving a wider share does.
    if (!window.confirm("Stop sharing this location? Your friend stops seeing it now. You can start sharing again later.")) return;
    try {
      await api(`/api/v1/locations/shares/${current.id}`, { method: "DELETE" });
      setStatus("Sharing revoked.");
      await onChanged?.();
      close();
    } catch (err) {
      setStatus(err.message, true);
    }
  }

  function close() {
    sheet.classList.add("hidden");
    $("share-summary").textContent = "";
    friendship = null;
    current = null;
  }

  $("share-save").addEventListener("click", save);
  $("share-revoke").addEventListener("click", revoke);
  $("share-close").addEventListener("click", close);
  for (const id of ["share-enabled", "share-precision", "share-duration"]) {
    $(id).addEventListener("change", refreshSummary);
  }
  $("share-label").addEventListener("input", refreshSummary);

  return { open, close };
}
