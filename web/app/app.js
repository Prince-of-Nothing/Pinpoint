// Pinpoint web UI — ES module, same-origin, no third-party code.
// Talks to /api/v1 with the session cookie + X-CSRF-Token double-submit.

import { createMap } from "./map.js";
import { drawerOutsideClickDismisses } from "./drawer-dismiss.js";
import { shouldFocusSearch } from "./search-shortcut.js";
import { initNavigation, formatDistance } from "./nav.js";
import { lineLengthMeters } from "./measure.js";
import { createAdminConsole } from "./admin.js";
import { createRecoveryDialog } from "./recovery.js";
import { createEmailChange } from "./email-change.js";
import { deletionRefusal } from "./account-delete.js";
import { offlineBannerState } from "./offline-banner.js";
import { createPasswordReset } from "./password-reset.js";
import { createSos } from "./sos.js";
import {
  avatarHue,
  friendName,
  friendRowModel,
  incomingRequestCount,
  initials,
  initSharing,
  liveNowSentence,
  liveStripModel,
  shareRowModel,
  shareSentence,
  visibleToCount,
  visibleToText,
} from "./sharing.js";
import { initAppearance } from "./appearance.js";
import { normalizeServerUrl, rememberServer } from "./server-address.js";
import { collectServiceStatus } from "./services.js";
import {
  cryptoAvailable,
  deleteIdentity,
  ensureIdentity,
  open,
  publicBundle,
  safetyNumber,
  seal,
} from "./message-crypto.js";

const state = {
  csrf: null,
  user: null,
  map: { lat: 47.0105, lon: 28.8638, zoom: 13 },
  locations: [],
  history: [],
  notes: [],
  trailVisible: false,
  messageConversations: [],
  messageUnread: 0,
  friendshipCount: 0,
  layers: { friends: true, notes: true },
};

let accountNameDirty = false;
let accountUsernameDirty = false;
// The address a code was sent to, while that code is waiting to be entered.
const emailChange = createEmailChange({ api });
const passwordReset = createPasswordReset({ api });
let authBusy = false;
let notePhotoData = null;
let pendingNotePoint = null;
let messageIdentity = null;
let messageIdentityAccount = null;
let messagePeer = null;
let messageSafety = null;
let messageThread = [];
// The newest thread request wins (see loadMessageThread). messageThreadReady is true
// only while the open conversation has loaded with the friend's key, so the composer
// cannot send before the peer is known.
let threadLoadSeq = 0;
let messageThreadReady = false;
// Messages per page. The server returns the newest page, and "Load older" asks for
// the page before the oldest one shown (before_id).
const MESSAGE_PAGE = 50;
let messageHasOlder = false;
let messageOlderBusy = false;
// Set when a chat is opened, so its first render starts at the newest message.
let messageScrollToNewest = false;
const THREAD_LOADING_TEXT = "Loading this conversation…";
// Unsent text per friend (keys are strings). Kept while the page is open.
const messageDrafts = new Map();
let messagePollBusy = false;

const $ = (id) => document.getElementById(id);

function show(el, visible) {
  el.classList.toggle("hidden", !visible);
}

function setStatus(text, isError = false) {
  const el = $("status");
  el.textContent = text || "";
  el.classList.toggle("error", isError);
}

// One tap on a place records a check-in there. It is an explicit action, kept
// on the account and listed only to its owner; nothing is tracked in the background.
async function checkInAtPlace(place) {
  const name = place.short_name || place.display_name || "this place";
  try {
    await api("/api/v1/locations/check-ins", {
      method: "POST",
      body: {
        latitude: place.latitude,
        longitude: place.longitude,
        note: name.slice(0, 2000),
        kind: "manual",
      },
    });
    setStatus(`Checked in at ${name}. Only you can see your check-ins.`);
  } catch (err) {
    setStatus(err.message || "Check-in failed. Try again.", true);
  }
}

// HTML minlength counts UTF-16 units while the server counts Unicode
// characters; a 4-emoji password is 8 units but only 4 characters.
function passwordTooShort(value) {
  return Array.from(value).length < 8;
}

// Emergency alert card. The flow lives in sos.js; the app supplies what it owns.
const sosCard = createSos({ $, show, api, setStatus, refresh, fmtTime });
// The one-time recovery code dialog. The flow lives in recovery.js.
const recoveryDialog = createRecoveryDialog({ $, show, setStatus });

// 401 codes that do not end the session (see api() below).
const SESSION_FREE_401_CODES = [
  "INVALID_CREDENTIALS",
  "INVALID_MFA_CODE",
  "INVALID_RECOVERY_CODE",
  "MFA_REQUIRED",
];

async function api(path, { method = "GET", body } = {}) {
  const headers = { Accept: "application/json" };
  if (body !== undefined) headers["Content-Type"] = "application/json";
  if (state.csrf && method !== "GET") headers["X-CSRF-Token"] = state.csrf;
  const res = await fetch(path, {
    method,
    headers,
    credentials: "include",
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  // Any authenticated response may re-arm the CSRF token (e.g. /auth/me
  // after a reload); the cookie itself is HttpOnly and unreadable to JS.
  const headerToken = res.headers.get("X-CSRF-Token");
  if (headerToken) state.csrf = headerToken;
  if (!res.ok) {
    const err = await res.json().catch(() => ({}));
    const msg = err?.error?.message || `HTTP ${res.status}`;
    // An expired or revoked session must not leave a signed-in shell full of
    // failed actions; return to the login form on the first 401. A wrong password,
    // a wrong or already-used authenticator code and a missing second factor are
    // also 401s, but the session is fine and the form that sent them keeps its place.
    if (res.status === 401 && !SESSION_FREE_401_CODES.includes(err?.error?.code)) resetToLogin();
    // The code travels with the error, so a caller can tell why a request failed.
    const failure = new Error(msg);
    failure.code = err?.error?.code;
    throw failure;
  }
  if (res.status === 204) return null;
  return res.json().catch(() => null);
}

function captureCsrf(res, body) {
  const header = res.headers.get("X-CSRF-Token");
  const token = body?.csrf_token || header;
  if (token) state.csrf = token;
}

// ---------------------------------------------------------------------------
// Auth
// ---------------------------------------------------------------------------
async function login(email, password, totp = "") {
  const payload = { email, password };
  if (totp) payload.totp = totp;
  const res = await fetch("/api/v1/auth/login", {
    method: "POST",
    headers: { "Content-Type": "application/json", Accept: "application/json" },
    credentials: "include",
    body: JSON.stringify(payload),
  });
  const body = await res.json().catch(() => ({}));
  if (!res.ok) throw new Error(body?.error?.message || `Login failed (HTTP ${res.status})`);
  captureCsrf(res, body);
  state.user = body.user;
  await enterApp();
}

async function register(email, password, fullName) {
  const res = await fetch("/api/v1/auth/register", {
    method: "POST",
    headers: { "Content-Type": "application/json", Accept: "application/json" },
    credentials: "include",
    body: JSON.stringify({ email, password, full_name: fullName }),
  });
  const body = await res.json().catch(() => ({}));
  if (!res.ok) throw new Error(body?.error?.message || `Registration failed (HTTP ${res.status})`);
  captureCsrf(res, body);
  state.user = body.user;
  await enterApp();
}

function resetToLogin() {
  state.user = null;
  liveSeen.clear();
  show($("live-strip"), false);
  state.csrf = null;
  state.locations = [];
  state.history = [];
  state.notes = [];
  pendingNotePoint = null;
  state.trailVisible = false;
  state.messageConversations = [];
  state.messageUnread = 0;
  state.friendshipCount = 0;
  const chatsLabel = $("chats-label");
  if (chatsLabel) chatsLabel.textContent = "Chats";
  setPeopleLabel(0);
  messagePeer = null;
  messageThread = [];
  messageDrafts.clear();
  messageSafety = null;
  messageIdentity = null;
  messageIdentityAccount = null;
  accountNameDirty = false;
  mapApi?.clearRoute();
  mapApi?.clearSelfLocation();
  sosCard.reset();
  mapApi?.clearTrail();
  mapApi?.setNoteMarkers([]);
  $("nav-banner").classList.add("hidden");
  $("place-sheet").classList.add("hidden");
  $("route-panel").classList.add("hidden");
  $("share-sheet").classList.add("hidden");
  $("message-sheet").classList.add("hidden");
  $("search-results").classList.add("hidden");
  $("saved-list").innerHTML = "";
  $("recent-list").innerHTML = "";
  show($("app-panel"), false);
  show($("session-bar"), false);
  show($("admin-tab"), false);
  $("user-handle").textContent = "";
  adminConsole?.close();
  recoveryDialog.close();
  show($("login-panel"), true);
  clearPasswordFields();
  $("login-password").value = "";
  $("login-totp").value = "";
  $("delete-confirm").value = "";
  $("delete-password").value = "";
  emailChange.forget();
  renderAccount();
}

async function logout() {
  try {
    await api("/api/v1/auth/logout", { method: "POST" });
  } catch (_) {
    // best effort; local state is cleared regardless
  }
  resetToLogin();
  setStatus("Signed out.");
}

async function enterApp() {
  show($("login-panel"), false);
  show($("session-bar"), true);
  show($("app-panel"), true);
  // The auth forms are hidden; clear the secrets so they do not linger in the DOM.
  for (const id of ["login-password", "login-totp", "register-password"]) {
    const input = $(id);
    if (input) input.value = "";
  }
  renderIdentity();
  updateAdminTab();
  loadEmailChange();
  // Desktop keeps the section cards in a right column; mobile opens them on
  // demand over the map.
  if (window.matchMedia?.("(min-width: 981px)").matches) {
    setDrawer(true, false);
  }
  // A temporary password blocks the API until it is rotated. Take the user
  // straight to the Account panel instead of letting every tab fail.
  if (state.user?.must_change_password) {
    setScreen("account");
    setDrawer(true, false);
    $("account-card")?.scrollIntoView({ block: "start" });
    setStatus(
      state.user.admin_reset_pending
        ? "An administrator set this temporary password. Change it before using the app."
        : "Change the temporary password before using the app.",
      true,
    );
  }
  ensureMap()
    .then((map) => map.map.invalidateSize())
    .catch(() => {});
  if (!sharing) {
    sharing = initSharing({
      api,
      setStatus,
      getUser: () => state.user,
      onChanged: refresh,
    });
  }
  await refresh();
}

function renderIdentity() {
  $("user-email").textContent = state.user?.email || "";
  const handle = state.user?.username;
  $("user-handle").textContent = handle ? `@${handle}` : "";
  const avatar = $("account-avatar");
  if (avatar) {
    avatar.textContent = state.user ? initials(state.user.full_name || handle || "") : "?";
    avatar.style.setProperty("--avatar-hue", String(avatarHue(state.user?.id ?? "")));
  }
  renderAccount();
}

function renderAccount() {
  const user = state.user;
  $("account-email").textContent = user?.email || "";
  const handle = user?.username;
  $("account-username").textContent = handle ? `@${handle}` : "No public username yet.";
  $("account-copy-username").disabled = !handle;
  const nameInput = $("account-name");
  if (!accountNameDirty && document.activeElement !== nameInput) {
    nameInput.value = user?.full_name || "";
  }
  const usernameInput = $("account-username-input");
  if (!accountUsernameDirty && document.activeElement !== usernameInput) {
    usernameInput.value = user?.username || "";
  }
  const anonymous = user?.auth_method === "anonymous";
  show($("password-form"), !anonymous);
  show($("password-anonymous-note"), anonymous);
  const waiting = emailChange.pending;
  show($("email-change-form"), !anonymous && !waiting);
  show($("email-confirm-form"), !anonymous && !!waiting);
  if (waiting) {
    // Says only what the server does for every address: a code goes out if the
    // address can take mail, and the page cannot tell whether one did.
    $("email-confirm-note").textContent =
      `If ${waiting.newEmail} can receive mail, a six-digit code is on its way to it. ` +
      `It expires in ${Math.ceil(waiting.expiresInSeconds / 60)} minutes.`;
  }
  show($("email-totp-label"), !!user?.mfa_enabled);
  show($("mfa-section"), !anonymous);
  if (!anonymous) loadMfaStatus();
  const deleteLabel = $("delete-password-label");
  if (deleteLabel) show(deleteLabel, !anonymous);
}

// Two-factor sign-in (TOTP). The server stores the secret; the page only shows
// the key once, at set-up, and never keeps it.
let mfaLoadedFor = null;
function renderMfa(enabled) {
  $("mfa-status").textContent = enabled
    ? "Two-factor sign-in is on. Sign-in asks for a code from your authenticator app."
    : "Two-factor sign-in is off.";
  show($("mfa-enable"), !enabled);
  show($("mfa-disable-form"), enabled);
  show($("mfa-setup"), false);
  $("mfa-secret").textContent = "";
  clearMfaQr();
}

function clearMfaQr() {
  $("mfa-qr").replaceChildren();
}

/** Show the enrolment QR code. The SVG comes from our own server and holds only square
 * modules. It is parsed as SVG and checked before it is inserted, so nothing else can
 * reach the page. A missing code leaves the manual key on its own. */
function showMfaQr(svg) {
  clearMfaQr();
  if (typeof svg !== "string" || !svg.startsWith("<svg")) return;
  const root = new DOMParser().parseFromString(svg, "image/svg+xml").documentElement;
  if (!root || root.nodeName.toLowerCase() !== "svg") return;
  $("mfa-qr").append(document.importNode(root, true));
}

async function loadMfaStatus() {
  if (!state.user || mfaLoadedFor === state.user.id) return;
  mfaLoadedFor = state.user.id;
  try {
    const body = await api("/api/v1/auth/mfa/status");
    renderMfa(Boolean(body?.mfa_enabled));
  } catch (err) {
    mfaLoadedFor = null;
    $("mfa-status").textContent = "Two-factor status is unavailable.";
    setStatus(err.message, true);
  }
}

// The server asks for the account password before it starts a new second factor. The field
// sits in the enable row, next to its button, and is created here so the markup stays as it is.
function mfaPasswordInput() {
  let input = document.getElementById("mfa-current-password");
  if (!input) {
    input = document.createElement("input");
    input.type = "password";
    input.id = "mfa-current-password";
    input.autocomplete = "current-password";
    input.placeholder = "Current password";
    input.setAttribute("aria-label", "Current password");
    input.maxLength = 128;
    $("mfa-enroll").before(input);
  }
  return input;
}

async function startMfaSetup() {
  const passwordField = mfaPasswordInput();
  const currentPassword = passwordField.value;
  if (!currentPassword) {
    passwordField.focus();
    setStatus("Enter your current password to set up two-factor sign-in.", true);
    return;
  }
  try {
    const body = await api("/api/v1/auth/mfa/enroll", {
      method: "POST",
      body: { current_password: currentPassword },
    });
    passwordField.value = "";
    $("mfa-secret").textContent = body.manual_key || body.secret;
    showMfaQr(body.qr_svg);
    show($("mfa-enable"), false);
    show($("mfa-setup"), true);
    $("mfa-code").value = "";
    $("mfa-code").focus();
    setStatus("Add the key to your authenticator app, then enter its code.");
  } catch (err) {
    passwordField.value = "";
    setStatus(err.message, true);
  }
}

async function verifyMfaSetup(event) {
  event.preventDefault();
  const code = $("mfa-code").value.trim();
  if (!/^\d{6}$/.test(code)) {
    setStatus("Enter the 6-digit code from your authenticator app.", true);
    return;
  }
  try {
    const body = await api("/api/v1/auth/mfa/verify", { method: "POST", body: { code } });
    renderMfa(Boolean(body?.mfa_enabled));
    setStatus("Two-factor sign-in is on.");
  } catch (err) {
    $("mfa-code").value = "";
    setStatus(err.message, true);
  }
}

async function disableMfa(event) {
  event.preventDefault();
  const code = $("mfa-disable-code").value.trim();
  if (!/^\d{6}$/.test(code)) {
    setStatus("Enter the 6-digit code from your authenticator app.", true);
    return;
  }
  try {
    const body = await api("/api/v1/auth/mfa/disable", { method: "POST", body: { code } });
    $("mfa-disable-code").value = "";
    renderMfa(Boolean(body?.mfa_enabled));
    setStatus("Two-factor sign-in is off.");
  } catch (err) {
    $("mfa-disable-code").value = "";
    setStatus(err.message, true);
  }
}

function clearPasswordFields() {
  for (const id of ["password-current", "password-new", "password-confirm"]) {
    const input = $(id);
    if (input) input.value = "";
  }
}

async function saveDisplayName() {
  if (!state.user) return;
  const name = $("account-name").value.trim();
  if (!name) {
    setStatus("Display name cannot be empty.", true);
    return;
  }
  try {
    const updated = await api(`/api/v1/users/${state.user.id}`, {
      method: "PATCH",
      body: { full_name: name },
    });
    state.user = { ...state.user, ...updated };
    accountNameDirty = false;
    renderIdentity();
    setStatus("Display name saved.");
  } catch (err) {
    setStatus(err.message, true);
  }
}

// Mirrors the server rule in src/server/usernames.rs (validate_chosen).
const USERNAME_SHAPE = /^[a-z0-9]+(-[a-z0-9]+)*$/;
async function saveUsername() {
  if (!state.user) return;
  const name = $("account-username-input").value.trim().toLowerCase();
  if (name.length < 3 || name.length > 24) {
    setStatus("Usernames are 3 to 24 characters.", true);
    return;
  }
  if (!USERNAME_SHAPE.test(name)) {
    setStatus("Use letters, numbers and single hyphens, without starting or ending with a hyphen.", true);
    return;
  }
  if (/^\d+$/.test(name.split("-").pop())) {
    setStatus("Names ending in a number are reserved. Choose another name.", true);
    return;
  }
  try {
    const updated = await api(`/api/v1/users/${state.user.id}`, {
      method: "PATCH",
      body: { username: name },
    });
    state.user = { ...state.user, ...updated };
    accountUsernameDirty = false;
    renderIdentity();
    setStatus("Username saved.");
  } catch (err) {
    setStatus(err.message, true);
  }
}

// Email change: a code goes to the new address first, and the account's email
// changes only after that code is entered. The server gives the same answer
// whether or not the address already has an account.
async function requestEmailChange() {
  if (!state.user) return;
  const newEmail = $("email-new").value.trim().toLowerCase();
  const password = $("email-password").value;
  const totp = $("email-totp").value.trim();
  if (!newEmail) {
    setStatus("Enter the new email address.", true);
    return;
  }
  if (!password) {
    setStatus("Enter your current password.", true);
    return;
  }
  try {
    await emailChange.request({
      newEmail,
      password,
      totp: state.user.mfa_enabled ? totp : undefined,
    });
    $("email-password").value = "";
    $("email-totp").value = "";
    renderAccount();
    setStatus("Code requested. Check the new inbox.");
  } catch (err) {
    setStatus(err.message, true);
  }
}

// Restores a waiting code after sign-in or a reload, so its confirm step is not lost.
async function loadEmailChange() {
  if (!state.user || state.user.auth_method === "anonymous") return;
  try {
    await emailChange.load();
  } catch (err) {
    setStatus(err.message, true);
  }
  renderAccount();
}

async function confirmEmailChange() {
  if (!state.user || !emailChange.pending) return;
  const code = $("email-code").value.trim();
  if (!/^\d{6}$/.test(code)) {
    setStatus("Enter the six-digit code.", true);
    return;
  }
  try {
    const updated = await emailChange.confirm(code);
    state.user = { ...state.user, ...updated };
    $("email-code").value = "";
    renderIdentity();
    setStatus("Email changed.");
  } catch (err) {
    // A wrong code keeps the step and the typed code. An ended code returns to the request step.
    renderAccount();
    setStatus(err.message, true);
  }
}

async function cancelEmailChange() {
  try {
    await emailChange.cancel();
    $("email-code").value = "";
    renderAccount();
    setStatus("Email change cancelled.");
  } catch (err) {
    setStatus(err.message, true);
  }
}

async function changePassword() {
  if (!state.user) return;
  const current = $("password-current").value;
  const next = $("password-new").value;
  const confirm = $("password-confirm").value;
  if (passwordTooShort(next)) {
    setStatus("Password must be at least 8 characters.", true);
    return;
  }
  if (next !== confirm) {
    setStatus("New passwords do not match.", true);
    return;
  }
  try {
    await api("/api/v1/auth/password/change", {
      method: "POST",
      body: {
        current_password: current,
        new_password: next,
        confirm_password: confirm,
      },
    });
    resetToLogin();
    setStatus("Password changed. Sign in again with the new password.");
  } catch (err) {
    clearPasswordFields();
    setStatus(err.message, true);
  }
}

async function deleteAccount() {
  if (!state.user) return;
  const confirm = $("delete-confirm").value.trim();
  const password = $("delete-password").value;
  const refusal = deletionRefusal({
    confirm,
    password,
    anonymous: state.user.auth_method === "anonymous",
  });
  if (refusal) {
    setStatus(refusal, true);
    return;
  }
  if (!window.confirm("Delete your account permanently? This cannot be undone.")) return;
  const accountKey = accountStorageKey();
  // Identities stored before the account nonce used the bare user id.
  const legacyKey = state.user?.id;
  try {
    await api("/api/v1/users/me", {
      method: "DELETE",
      body: { confirm, current_password: password || null },
    });
    // The account is gone server-side; drop the local message identity too.
    try {
      await deleteIdentity(accountKey);
      if (legacyKey != null && String(legacyKey) !== accountKey) {
        await deleteIdentity(legacyKey);
      }
    } catch (_) {
      // Best effort: a missing key is already deleted.
    }
    try {
      localStorage.removeItem(verifiedStorageKey(accountKey));
      localStorage.removeItem(bundlesStorageKey(accountKey));
      if (legacyKey != null && String(legacyKey) !== accountKey) {
        localStorage.removeItem(verifiedStorageKey(String(legacyKey)));
        localStorage.removeItem(bundlesStorageKey(String(legacyKey)));
      }
    } catch (_) {
      // Storage can be unavailable in private mode.
    }
    resetToLogin();
    setStatus("Account deleted.");
  } catch (err) {
    setStatus(err.message, true);
  }
}

async function refresh() {
  try {
    const me = await api("/api/v1/auth/me");
    state.user = me;
    renderIdentity();
    updateAdminTab();
  } catch (_) {
    show($("app-panel"), false);
    show($("session-bar"), false);
    show($("login-panel"), true);
    return;
  }
  // A temporary password blocks every other API route; the Account panel
  // handles the rotation, so do not fire requests that will 403.
  if (state.user?.must_change_password) return;
  const [friendships, shares, locations, sessions, history, notes, emergencies] =
    await Promise.all([
      api("/api/v1/friendships/").catch(() => []),
      api("/api/v1/locations/shares").catch(() => []),
      api("/api/v1/locations/friends").catch(() => []),
      api("/api/v1/auth/sessions").catch(() => ({ sessions: [] })),
      api("/api/v1/locations/history").catch(() => []),
      api("/api/v1/locations/notes").catch(() => []),
      api("/api/v1/locations/emergency").catch(() => []),
    ]);
  state.locations = Array.isArray(locations) ? locations : [];
  state.history = Array.isArray(history) ? history : [];
  state.notes = Array.isArray(notes) ? notes : [];
  const friends = Array.isArray(friendships) ? friendships : [];
  renderFriends(friends);
  renderShares(Array.isArray(shares) ? shares : [], friends);
  renderLocations(state.locations);
  renderToday();
  renderNotes();
  sosCard.render(Array.isArray(emergencies) ? emergencies : []);
  renderSessions(Array.isArray(sessions?.sessions) ? sessions.sessions : []);
  await refreshMessages();
  updateMap();
  nav?.refreshStorage();
  updateMapEmptyState();
}

// ---------------------------------------------------------------------------
// Rendering
// ---------------------------------------------------------------------------
// People rows: avatar, name over a one-line status, and at most one or two
// visible actions; the rest live in a "⋯" menu. Built from DOM nodes only.
function personAvatar(name, hue) {
  const avatar = document.createElement("span");
  avatar.className = "avatar";
  avatar.setAttribute("aria-hidden", "true");
  avatar.textContent = initials(name);
  // CSSOM custom property, not a style attribute: allowed by the CSP.
  avatar.style.setProperty("--avatar-hue", String(hue));
  return avatar;
}

function personText(name, status, handle = "") {
  const text = document.createElement("span");
  text.className = "person-text";
  const title = document.createElement("span");
  title.className = "person-name";
  title.textContent = name;
  if (handle) {
    const sub = document.createElement("span");
    sub.className = "person-handle";
    sub.textContent = handle;
    title.append(" ", sub);
  }
  const line = document.createElement("span");
  line.className = "person-status";
  line.textContent = status;
  text.append(title, line);
  return text;
}

function rowButton(label, onClick, primary = false) {
  const button = document.createElement("button");
  button.type = "button";
  button.textContent = label;
  if (!primary) button.className = "secondary";
  button.addEventListener("click", onClick);
  return button;
}

function rowMenu(items) {
  const menu = document.createElement("details");
  menu.className = "row-menu";
  const summary = document.createElement("summary");
  summary.setAttribute("aria-label", "More actions");
  summary.textContent = "⋯";
  const list = document.createElement("div");
  list.className = "row-menu-list";
  for (const { label, run, danger } of items) {
    const item = rowButton(label, () => {
      menu.open = false;
      run();
    });
    item.className = danger ? "row-menu-item danger-text" : "row-menu-item";
    list.appendChild(item);
  }
  menu.append(summary, list);
  return menu;
}

function personRow(className, avatar, text, actions = []) {
  const li = document.createElement("li");
  li.className = `person ${className}`.trim();
  const tools = document.createElement("span");
  tools.className = "person-actions";
  tools.append(...actions);
  li.append(avatar, text, tools);
  return li;
}

function showFriendOnMap(loc) {
  // On phones the drawer covers the map; get it out of the way first.
  if (window.matchMedia?.("(max-width: 980px)").matches) setDrawer(false);
  ensureMap()
    .then((map) =>
      map.map.flyTo([Number(loc.latitude), Number(loc.longitude)], Math.max(map.map.getZoom(), 15), {
        duration: 0.6,
      }),
    )
    .catch(() => {});
}

const FRIEND_ORDER = { incoming: 0, friend: 1, outgoing: 2, rejected: 3 };

/** The People tab shows how many requests are waiting for an answer. */
function setPeopleLabel(incoming) {
  const label = $("friends-label");
  if (label) label.textContent = incoming > 0 ? `People (${incoming})` : "People";
}

function renderFriends(items) {
  // Only non-rejected rows can become an accepted friendship, and messages
  // need one; the poll below is pointless before that.
  state.friendshipCount = items.filter((f) => f.status !== "rejected").length;
  setPeopleLabel(incomingRequestCount(items, state.user?.id));
  const ul = $("friends-list");
  ul.innerHTML = "";
  if (!items.length) {
    ul.innerHTML =
      '<li class="muted">No friends yet. Add someone by their username above, and they can accept.</li>';
    return;
  }
  const me = state.user?.id;
  const rows = items
    .map((f) => ({ f, m: friendRowModel(f, me, state.locations) }))
    .sort(
      (a, b) =>
        FRIEND_ORDER[a.m.kind] - FRIEND_ORDER[b.m.kind] ||
        a.m.name.localeCompare(b.m.name),
    );
  for (const { f, m } of rows) {
    const actions = [];
    if (m.kind === "incoming") {
      actions.push(
        rowButton("Accept", () => respond(f.id, "accept"), true),
        rowButton("Decline", () => respond(f.id, "reject")),
      );
    } else if (m.kind === "friend") {
      if (m.location) {
        const loc = m.location;
        actions.push(rowButton("Show on map", () => showFriendOnMap(loc)));
      }
      actions.push(rowButton("Message", () => openMessageThread(m.friendId, friendName(f, me))));
      const menu = [
        {
          label: "Sharing settings",
          run: () => {
            releaseDrawerForSheet();
            sharing?.open(f);
          },
        },
        {
          label: "Remove friend",
          danger: true,
          run: () =>
            removeFriendship(
              f.id,
              "Remove this friend? Any location shares with them stop too.",
              "Friend removed.",
            ),
        },
      ];
      actions.push(rowMenu(menu));
    } else if (m.kind === "outgoing") {
      actions.push(
        rowButton("Cancel", () =>
          removeFriendship(f.id, "Cancel this friend request?", "Friend request cancelled."),
        ),
      );
    }
    ul.appendChild(
      personRow(
        m.kind,
        personAvatar(m.name, m.hue),
        personText(m.name, m.status, m.handle),
        actions,
      ),
    );
  }
}
async function removeFriendship(id, confirmation, message) {
  if (!window.confirm(confirmation)) return;
  try {
    await api(`/api/v1/friendships/${id}`, { method: "DELETE" });
    setStatus(message);
    await refresh();
  } catch (error) {
    setStatus(error.message, true);
  }
}

function renderShares(items, friendships = []) {
  const ul = $("shares-list");
  // The quiet line says how many people can see my location right now. The
  // publish flow reaches this through refresh(), so it stays current with it.
  const visible = visibleToCount(items, friendships);
  const visibleLine = $("shares-now");
  if (visibleLine) {
    visibleLine.textContent = visibleToText(visible);
    visibleLine.classList.toggle("hidden", !visible);
  }
  ul.innerHTML = "";
  const rows = items
    .map((share) => ({ share, model: shareRowModel(share) }))
    .filter(({ model }) => model.isGrant);
  if (!rows.length) {
    ul.innerHTML = '<li class="muted">You are not sharing your location.</li>';
    return;
  }
  for (const { share: s, model } of rows) {
    const friendship =
      friendships.find((f) => f.id === s.friendship_id) || { id: s.friendship_id };
    const friendId =
      friendship.requester_id === state.user?.id ? friendship.receiver_id : friendship.requester_id;
    // Same name as the Friends list: the display name when their location is visible.
    const name =
      state.locations.find((loc) => loc.user_id === friendId)?.user_name ||
      friendName(friendship, state.user?.id);
    const actions = [];
    if (model.canShareAgain) {
      actions.push(rowButton("Share again", () => sharing?.open(friendship), true));
      const again = document.createElement("button");
      again.textContent = "Share again";
      again.className = "secondary";
      again.onclick = () => {
        releaseDrawerForSheet();
        sharing?.open(friendship);
      };
      li.appendChild(again);
    } else if (model.canPauseResume) {
      const active = model.status === "active";
      actions.push(rowButton(active ? "Pause" : "Resume", () => toggleShare(s.id, !active)));
    }
    actions.push(rowButton("Revoke", () => revokeShare(s)));
    ul.appendChild(
      personRow(
        `share-${model.status}`,
        personAvatar(name, avatarHue(friendId ?? s.friendship_id)),
        personText(name, shareSentence(s)),
        actions,
      ),
    );
  }
}

// "Sharing with you": the people whose location I can see right now, on the
// map itself. Sunflower ring = updated in the last 15 minutes. A ring pulses
// once when that friend's location changes (not on first render).
const liveSeen = new Map();
function renderLiveStrip(items) {
  const strip = $("live-strip");
  const list = $("live-strip-list");
  if (!strip || !list) return;
  const entries = liveStripModel(items, liveSeen);
  liveSeen.clear();
  for (const loc of items) liveSeen.set(loc.user_id, loc.updated_at);
  show(strip, entries.length > 0);
  list.innerHTML = "";
  for (const entry of entries) {
    const item = document.createElement("li");
    const button = document.createElement("button");
    button.type = "button";
    // An unresolved SOS from this friend comes with their location (consent applies).
    const sos = Boolean(entry.location && entry.location.emergency);
    button.className = ["live-person", entry.live ? "is-live" : "", entry.pulse ? "pulse" : "", sos ? "is-sos" : ""]
      .filter(Boolean)
      .join(" ");
    button.setAttribute(
      "aria-label",
      sos
        ? `SOS from ${entry.name}. Show on the map`
        : `Show ${entry.name} on the map, updated ${entry.age}`,
    );
    const avatar = personAvatar(entry.name, entry.hue);
    const age = document.createElement("span");
    age.className = "live-age";
    age.textContent = entry.age;
    button.append(avatar, age);
    button.addEventListener("click", () => showFriendOnMap(entry.location));
    item.appendChild(button);
    list.appendChild(item);
  }
}

function renderLocations(items) {
  renderLiveStrip(items);
  const ul = $("locations-list");
  ul.innerHTML = "";
  const count = $("live-now-count");
  if (count) count.textContent = `${items.length} sharing`;
  if (!items.length) {
    ul.innerHTML = '<li class="muted">Nobody is sharing with you right now.</li>';
    return;
  }
  for (const loc of items) {
    const name = loc.user_name || "Friend";
    const row = personRow(
      "",
      personAvatar(name, avatarHue(loc.user_id)),
      personText(name, liveNowSentence(loc)),
      [rowButton("Show on map", () => showFriendOnMap(loc))],
    );
    // Coordinates stay one hover away instead of being the headline.
    row.title = `${Number(loc.latitude).toFixed(4)}, ${Number(loc.longitude).toFixed(4)}`;
    ul.appendChild(row);
  }
}

function renderToday() {
  const points = Array.isArray(state.history) ? state.history : [];
  const count = $("today-count");
  if (count) count.textContent = `${points.length} ${points.length === 1 ? "point" : "points"}`;
  const list = $("trail-list");
  if (list) {
    list.innerHTML = "";
    for (const point of [...points].reverse().slice(0, 12)) {
      const li = document.createElement("li");
      const time = document.createElement("time");
      time.dateTime = point.recorded_at;
      time.textContent = new Date(point.recorded_at).toLocaleTimeString([], {
        hour: "2-digit",
        minute: "2-digit",
      });
      const coords = document.createElement("span");
      coords.className = "coords";
      coords.textContent = `${Number(point.latitude).toFixed(4)}, ${Number(point.longitude).toFixed(4)}`;
      li.append(time, coords);
      list.append(li);
    }
  }
  const toggle = $("trail-toggle");
  if (toggle) {
    toggle.disabled = points.length < 2;
    toggle.textContent = state.trailVisible ? "Hide trail" : "Show trail";
    toggle.setAttribute("aria-pressed", String(state.trailVisible));
  }
  const summary = $("today-summary");
  if (summary) {
    summary.textContent = points.length
      ? "Your private trail for the last 24 hours. It never leaves your account."
      : "No points yet. Publish your location or use GPS to add a point.";
  }
}

function renderNotes() {
  const ul = $("notes-list");
  if (!ul) return;
  ul.innerHTML = "";
  if (!state.notes.length) {
    ul.innerHTML = '<li class="muted">No notes yet. Pan the map and add one.</li>';
    return;
  }
  for (const note of [...state.notes].reverse()) {
    const li = document.createElement("li");
    const details = document.createElement("details");
    details.dataset.noteId = String(note.id);
    const summary = document.createElement("summary");
    summary.textContent = note.label || "Private note";
    const body = document.createElement("div");
    body.className = "note-body";
    const message = document.createElement("p");
    message.textContent = note.message;
    body.append(message);
    if (note.photo) {
      const img = document.createElement("img");
      img.src = note.photo;
      img.alt = note.label ? `Photo for ${note.label}` : "Private note photo";
      img.loading = "lazy";
      body.append(img);
    }
    const meta = document.createElement("p");
    meta.className = "muted small";
    meta.textContent = `${Number(note.latitude).toFixed(4)}, ${Number(note.longitude).toFixed(4)} · ${fmtTime(note.created_at)}`;
    body.append(meta);
    const actions = document.createElement("div");
    actions.className = "note-actions";
    const show = document.createElement("button");
    show.type = "button";
    show.className = "secondary";
    show.textContent = "Show on map";
    show.onclick = () => showNote(note);
    const del = document.createElement("button");
    del.type = "button";
    del.className = "secondary";
    del.textContent = "Delete";
    del.onclick = () => deleteNote(note.id);
    actions.append(show, del);
    body.append(actions);
    details.append(summary, body);
    li.append(details);
    ul.append(li);
  }
}

function showNote(note) {
  const lat = Number(note.latitude);
  const lon = Number(note.longitude);
  ensureMap()
    .then((map) => map.map.flyTo([lat, lon], Math.max(map.map.getZoom(), 15), { duration: 0.6 }))
    .catch(() => {});
  const details = document.querySelector(`#notes-list details[data-note-id="${note.id}"]`);
  if (details) {
    details.open = true;
    details.scrollIntoView({ block: "nearest" });
  }
}

async function deleteNote(id) {
  if (!window.confirm("Delete this private note?")) return;
  try {
    await api(`/api/v1/locations/notes/${id}`, { method: "DELETE" });
    setStatus("Note deleted.");
    await refresh();
  } catch (error) {
    setStatus(error.message, true);
  }
}

async function readNotePhoto(file) {
  if (!/^image\/(jpeg|png)$/.test(file.type)) {
    throw new Error("Choose a JPEG or PNG photo.");
  }
  if (file.size > 8 * 1024 * 1024) {
    throw new Error("Photo must be under 8 MB.");
  }
  const bitmap = await createImageBitmap(file);
  const scale = Math.min(1, 1024 / Math.max(bitmap.width, bitmap.height));
  const canvas = document.createElement("canvas");
  canvas.width = Math.max(1, Math.round(bitmap.width * scale));
  canvas.height = Math.max(1, Math.round(bitmap.height * scale));
  canvas.getContext("2d").drawImage(bitmap, 0, 0, canvas.width, canvas.height);
  bitmap.close?.();
  return canvas.toDataURL("image/jpeg", 0.82);
}

const EMPTY_MAP_DISMISSED_KEY = "pinpoint.emptyMapDismissed";

function emptyMapDismissed() {
  try {
    return sessionStorage.getItem(EMPTY_MAP_DISMISSED_KEY) === "1";
  } catch {
    return false;
  }
}

async function updateMapEmptyState() {
  const el = $("map-empty-state");
  if (!el) return;
  let pack = false;
  try {
    const { listPacks } = await import("./offline.js");
    const packs = await listPacks();
    pack = Array.isArray(packs) && packs.length > 0;
  } catch {
    // The offline module may not be ready; keep the prompt visible.
  }
  const online = Boolean($("online-map-toggle")?.checked);
  // A basemap is available when the server keeps the pack too.
  const local = Boolean(await serverPackUrl());
  el.classList.toggle("hidden", online || pack || local || emptyMapDismissed());
  const download = $("offline-map-download");
  if (download) download.hidden = pack;
}

function escapeHtml(s) {
  return String(s ?? "").replace(/[&<>"']/g, (c) => ({
    "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;",
  }[c]));
}

function fmtTime(iso) {
  const d = new Date(iso);
  return Number.isNaN(d.getTime()) ? "unknown" : d.toLocaleString();
}

function renderSessions(items) {
  const ul = $("sessions-list");
  ul.innerHTML = "";
  if (!items.length) {
    ul.innerHTML = '<li class="muted">No active sessions.</li>';
    return;
  }
  for (const s of items) {
    const li = document.createElement("li");
    li.innerHTML = `<span>${escapeHtml(s.auth_method)} · ${escapeHtml(s.id)}…</span>
      <span class="badge ${s.current ? "accepted" : "pending"}">${s.current ? "this device" : "active"}</span>
      <span class="muted">${escapeHtml(fmtTime(s.last_activity))}</span>`;
    const revoke = document.createElement("button");
    revoke.textContent = s.current ? "Sign out" : "Revoke";
    revoke.className = "secondary";
    revoke.onclick = () => revokeSession(s.id, s.current);
    li.appendChild(revoke);
    ul.appendChild(li);
  }
}

// ---------------------------------------------------------------------------
// End-to-end encrypted messages (ECIES; see web/app/message-crypto.js)
// ---------------------------------------------------------------------------

// Namespace local keys by the server-issued nonce, not the numeric id: a
// reset database can give a new account an id that an old account used.
function accountStorageKey(user = state.user) {
  if (!user) return "";
  return user.account_nonce ? `${user.id}:${user.account_nonce}` : String(user.id);
}

function verifiedStorageKey(key = accountStorageKey()) {
  return `pinpoint-message-verified-${key}`;
}

const MAX_PEER_BUNDLES = 8;

function bundlesStorageKey(key = accountStorageKey()) {
  return `pinpoint-message-bundles-${key}`;
}

function loadPeerBundles() {
  if (!state.user) return {};
  try {
    return JSON.parse(localStorage.getItem(bundlesStorageKey())) || {};
  } catch (_) {
    return {};
  }
}

function savePeerBundle(peerId, bundle) {
  if (!state.user || !bundle?.x25519 || !bundle?.ed25519) return;
  const all = loadPeerBundles();
  const key = String(peerId);
  const list = Array.isArray(all[key]) ? all[key] : [];
  if (
    list.some(
      (known) =>
        known.x25519 === bundle.x25519 && known.ed25519 === bundle.ed25519,
    )
  ) {
    return;
  }
  list.push({ x25519: bundle.x25519, ed25519: bundle.ed25519 });
  if (list.length > MAX_PEER_BUNDLES) {
    list.splice(0, list.length - MAX_PEER_BUNDLES);
  }
  all[key] = list;
  try {
    localStorage.setItem(bundlesStorageKey(), JSON.stringify(all));
  } catch (_) {
    // Storage can be unavailable in private mode.
  }
}

function peerBundlesFor(peerId, current) {
  const all = loadPeerBundles();
  const list = Array.isArray(all[String(peerId)]) ? [...all[String(peerId)]] : [];
  if (
    current?.x25519 &&
    current?.ed25519 &&
    !list.some(
      (known) =>
        known.x25519 === current.x25519 && known.ed25519 === current.ed25519,
    )
  ) {
    list.push(current);
  }
  return list;
}

function loadVerifiedPeers() {
  if (!state.user) return {};
  try {
    return JSON.parse(localStorage.getItem(verifiedStorageKey())) || {};
  } catch (_) {
    return {};
  }
}

function saveVerifiedPeer(peerId, value) {
  if (!state.user || !value) return;
  const verified = loadVerifiedPeers();
  verified[String(peerId)] = value;
  try {
    localStorage.setItem(
      verifiedStorageKey(),
      JSON.stringify(verified),
    );
  } catch (_) {
    // Storage can be unavailable in private mode.
  }
}

function renderMessageSafety() {
  const label = $("message-safety");
  const button = $("message-verify");
  if (!label || !button) return;
  if (!messagePeer?.key) {
    label.textContent = messagePeer
      ? "This friend has not enabled encrypted messages yet."
      : "";
    button.classList.add("hidden");
    return;
  }
  if (!messageSafety) {
    label.textContent = "";
    button.classList.add("hidden");
    return;
  }
  const verified = loadVerifiedPeers()[String(messagePeer.user_id)];
  if (verified === messageSafety) {
    label.textContent = `Safety number: ${messageSafety} \u00b7 Verified`;
    button.classList.add("hidden");
    return;
  }
  label.textContent = verified
    ? `Safety number changed. Compare again: ${messageSafety}`
    : `Safety number: ${messageSafety}`;
  button.textContent = verified ? "Mark as verified again" : "Mark as verified";
  button.classList.remove("hidden");
}

async function ensureMessageIdentity() {
  if (!state.user) return null;
  const accountKey = accountStorageKey();
  if (messageIdentity && messageIdentityAccount === accountKey) {
    return messageIdentity;
  }
  const note = $("messages-crypto-note");
  if (!cryptoAvailable()) {
    if (note) {
      note.textContent =
        "This browser cannot use encrypted messages. Use a current Chrome/Edge or the Android app.";
    }
    return null;
  }
  try {
    messageIdentity = await ensureIdentity(accountKey);
    messageIdentityAccount = accountKey;
    await api("/api/v1/messages/key", {
      method: "PUT",
      body: publicBundle(messageIdentity),
    });
    if (note) note.textContent = "";
    return messageIdentity;
  } catch (error) {
    messageIdentity = null;
    messageIdentityAccount = null;
    if (note) note.textContent = error?.message || "Encrypted messages are unavailable.";
    return null;
  }
}

async function refreshMessages() {
  if (!state.user) return;
  const identity = await ensureMessageIdentity();
  if (!identity) {
    renderMessages();
    return;
  }
  try {
    const [inbox, unread] = await Promise.all([
      api("/api/v1/messages/conversations"),
      api("/api/v1/messages/unread"),
    ]);
    state.messageConversations = Array.isArray(inbox?.conversations)
      ? inbox.conversations
      : [];
    state.messageUnread = Number(unread?.unread) || 0;
    renderMessages();
  } catch (error) {
    console.info("[pinpoint] message inbox refresh failed", error?.message || error);
  }
}

function renderMessages() {
  const ul = $("conversations-list");
  if (!ul) return;
  ul.innerHTML = "";
  const unread = Number(state.messageUnread) || 0;
  $("messages-unread").textContent = `${unread} unread`;
  // The count sits on the tab icon as a pill, so the label stays "Chats".
  const tab = $("chats-label");
  if (tab) tab.textContent = "Chats";
  const badge = $("chats-badge");
  if (badge) {
    badge.textContent = unread > 0 ? (unread > 99 ? "99+" : String(unread)) : "";
    badge.classList.toggle("hidden", unread === 0);
  }
  // Screen readers hear the count in the tab name, not as a bare number.
  document
    .querySelector('.tab[data-tab="chats"]')
    ?.setAttribute("aria-label", unread > 0 ? `Chats, ${unread} unread` : "Chats");
  if (!state.messageConversations.length) {
    ul.innerHTML =
      '<li class="muted">No conversations yet. Add a friend and send the first message.</li>';
    return;
  }
  for (const conversation of state.messageConversations) {
    const li = document.createElement("li");
    const button = document.createElement("button");
    button.type = "button";
    button.className = "secondary";
    const name = conversation.full_name || `@${conversation.username || "friend"}`;
    button.textContent =
      conversation.unread > 0 ? `${name} (${conversation.unread})` : name;
    button.addEventListener("click", () =>
      openMessageThread(conversation.user_id, name),
    );
    li.appendChild(button);
    if (conversation.last_message_at) {
      const meta = document.createElement("span");
      meta.className = "muted small";
      meta.textContent = fmtTime(conversation.last_message_at);
      li.appendChild(meta);
    }
    ul.appendChild(li);
  }
}

async function openMessageThread(friendId, name) {
  if (!state.user) return;
  setDrawer(false);
  messagePeer = { user_id: friendId, full_name: name || "Chat", key: null };
  messageThread = [];
  messageHasOlder = false;
  messageScrollToNewest = true;
  messageSafety = null;
  // Each friend keeps their own unsent text, which shows only in that friend's chat.
  $("message-input").value = messageDrafts.get(String(friendId)) ?? "";
  setThreadReady(false);
  $("message-peer").textContent = name || "Chat";
  renderMessageSafety();
  $("message-thread").textContent = "Loading…";
  // Send is closed until the thread loads, and Enter does nothing on a closed button,
  // so the status line says why.
  $("message-status").textContent = THREAD_LOADING_TEXT;
  show($("message-sheet"), true);
  // The sheet replaced the drawer on narrow screens; start in the composer.
  $("message-input")?.focus();
  await loadMessageThread(friendId);
}

/** Enables Send only while the open conversation has loaded with the friend's key. */
function setThreadReady(ready) {
  messageThreadReady = Boolean(ready);
  const send = $("message-form")?.querySelector('button[type="submit"]');
  if (send) send.disabled = !messageThreadReady;
}

async function loadMessageThread(friendId) {
  // The newest request wins. A request made while another is in flight supersedes
  // it rather than being skipped, and a reply that comes back after the sheet has
  // moved to another friend is dropped, so one friend's messages never appear under
  // another friend's name, and a send always goes to the friend shown.
  const seq = ++threadLoadSeq;
  const stillCurrent = () =>
    seq === threadLoadSeq && Number(messagePeer?.user_id) === Number(friendId);
  try {
    const identity = await ensureMessageIdentity();
    if (!stillCurrent()) return;
    if (!identity) {
      $("message-thread").textContent =
        "Encrypted messages are unavailable in this browser.";
      return;
    }
    const thread = await api(`/api/v1/messages/${friendId}?limit=${MESSAGE_PAGE}`);
    if (!stillCurrent()) return;
    messagePeer = thread.peer;
    const peerKey = thread.peer?.key || null;
    if (peerKey) savePeerBundle(friendId, peerKey);
    const myBundle = publicBundle(identity);
    const rows = await decryptThreadMessages(identity, thread.messages, peerKey, friendId);
    if (!stillCurrent()) return;
    // A reload of the newest page keeps the older messages already loaded above it.
    // The page is oldest first, so its first row is the boundary.
    const boundaryId = rows[0]?.id;
    const kept = boundaryId == null ? [] : messageThread.filter((message) => message.id < boundaryId);
    messageThread = [...kept, ...rows];
    if (!kept.length) messageHasOlder = rows.length >= MESSAGE_PAGE;
    $("message-peer").textContent = thread.peer?.full_name || "Chat";
    const safety = peerKey
      ? await safetyNumber(myBundle, state.user.id, peerKey, friendId)
      : null;
    if (!stillCurrent()) return;
    messageSafety = safety;
    renderMessageSafety();
    renderMessageThread();
    setThreadReady(Boolean(peerKey));
    // Replace only the loading line; a "Sent." line from a send must stay.
    if ($("message-status").textContent === THREAD_LOADING_TEXT) {
      $("message-status").textContent = peerKey
        ? ""
        : "This friend has not enabled encrypted messages yet.";
    }
    // Only write read state when the friend's copy actually changed.
    const hasUnread = (thread.messages || []).some(
      (message) => message.sender_id === friendId && !message.read_at,
    );
    if (hasUnread) {
      await api("/api/v1/messages/read", {
        method: "POST",
        body: { friend_id: friendId },
      });
    }
    await refreshMessages();
  } catch (error) {
    if (seq === threadLoadSeq) {
      $("message-thread").textContent =
        error?.message || "Could not load this conversation.";
      if ($("message-status").textContent === THREAD_LOADING_TEXT) {
        $("message-status").textContent = "This conversation has not loaded. Open it again to retry.";
      }
    }
  }
}

/**
 * Decrypts one page of envelopes, oldest first in, oldest first out. Mine open with
 * my own bundle; theirs open with each bundle known for the friend, newest first. A
 * message that opens with none keeps `text: null` and shows as undecryptable.
 */
async function decryptThreadMessages(identity, messages, peerKey, friendId) {
  const peerBundles = peerKey ? peerBundlesFor(friendId, peerKey) : [];
  const myBundle = publicBundle(identity);
  const rows = [];
  for (const message of messages || []) {
    const mine = message.sender_id === state.user.id;
    let text = null;
    if (mine) {
      text = await open(
        identity,
        myBundle,
        message.sender_id,
        message.recipient_id,
        message,
        false,
      );
    } else {
      for (const bundle of [...peerBundles].reverse()) {
        text = await open(
          identity,
          bundle,
          message.sender_id,
          message.recipient_id,
          message,
          true,
        );
        if (text !== null) break;
      }
    }
    rows.push({ ...message, mine, text });
  }
  return rows;
}

/** "Load older": fetches the page before the oldest message shown and prepends it. */
async function loadOlderMessages() {
  const friendId = messagePeer?.user_id;
  const oldestId = messageThread[0]?.id;
  if (messageOlderBusy || !friendId || oldestId == null || !messageHasOlder) return;
  messageOlderBusy = true;
  try {
    const identity = await ensureMessageIdentity();
    if (!identity) return;
    const page = await api(
      `/api/v1/messages/${friendId}?limit=${MESSAGE_PAGE}&before_id=${oldestId}`,
    );
    // The sheet may have moved to another friend, or the list changed, while this loaded.
    if (Number(messagePeer?.user_id) !== Number(friendId) || messageThread[0]?.id !== oldestId) {
      return;
    }
    const older = await decryptThreadMessages(identity, page.messages, messagePeer.key, friendId);
    messageThread = [...older, ...messageThread];
    messageHasOlder = (page.messages || []).length >= MESSAGE_PAGE;
    renderMessageThread({ keepPosition: true });
  } catch (error) {
    $("message-status").textContent = error?.message || "Could not load older messages.";
  } finally {
    messageOlderBusy = false;
  }
}

function renderMessageThread({ keepPosition = false } = {}) {
  const container = $("message-thread");
  // Distance from the end of the thread, so the reader's place survives a re-render.
  const distanceFromBottom = container.scrollHeight - container.scrollTop;
  const wasAtNewest = distanceFromBottom - container.clientHeight <= 24;
  container.innerHTML = "";
  if (messageHasOlder) {
    const older = document.createElement("button");
    older.type = "button";
    older.className = "secondary message-older";
    older.textContent = "Load older messages";
    older.addEventListener("click", loadOlderMessages);
    container.appendChild(older);
  }
  if (!messageThread.length) {
    const empty = document.createElement("p");
    empty.className = "muted";
    empty.textContent = "No messages yet. Say hello.";
    container.appendChild(empty);
    return;
  }
  for (const message of messageThread) {
    const row = document.createElement("div");
    row.className = `message-row ${message.mine ? "mine" : "theirs"}`;
    const bubble = document.createElement("div");
    bubble.className = "message-bubble";
    bubble.textContent =
      message.text ?? "Unable to decrypt this message (the key changed).";
    const meta = document.createElement("span");
    meta.className = "message-meta";
    meta.textContent = `${fmtTime(message.created_at)}${
      message.mine && message.read_at ? " · read" : ""
    }`;
    bubble.appendChild(meta);
    row.appendChild(bubble);
    container.appendChild(row);
  }
  // A reader who was at the newest message stays there, and a chat that has just been
  // opened starts there. Anyone who scrolled up keeps their place when the thread
  // reloads, including after "Load older".
  if (!keepPosition && (messageScrollToNewest || wasAtNewest)) {
    container.scrollTop = container.scrollHeight;
  } else {
    container.scrollTop = container.scrollHeight - distanceFromBottom;
  }
  messageScrollToNewest = false;
}

async function sendMessage(event) {
  event.preventDefault();
  if (!messagePeer || !state.user) return;
  const input = $("message-input");
  const text = input.value.trim();
  if (!text) return;
  if (!messageThreadReady) {
    $("message-status").textContent = "This conversation has not loaded yet.";
    return;
  }
  // The friend this message is for is fixed here. The sheet may move to another friend
  // while the message is sealed and sent, and the message must still go to this one.
  const peer = messagePeer;
  try {
    const identity = await ensureMessageIdentity();
    if (!identity) throw new Error("Encrypted messages are unavailable.");
    if (!peer.key) {
      throw new Error("This friend has not enabled encrypted messages yet.");
    }
    const sealed = await seal(identity, peer.key, state.user.id, peer.user_id, text);
    if (!sealed) throw new Error("Message must be 1-2000 characters.");
    await api("/api/v1/messages", {
      method: "POST",
      body: { recipient_id: peer.user_id, message: sealed },
    });
    // Sent: this friend's unsent text is gone. The composer changes only if the
    // sheet still shows this friend.
    messageDrafts.delete(String(peer.user_id));
    if (Number(messagePeer?.user_id) === Number(peer.user_id)) {
      input.value = "";
      $("message-status").textContent = "Sent.";
      await loadMessageThread(peer.user_id);
    }
  } catch (error) {
    // The text is still this friend's unsent draft, so it stays put.
    if (Number(messagePeer?.user_id) === Number(peer.user_id)) {
      $("message-status").textContent = error?.message || "Could not send.";
    }
  }
}

$("message-close")?.addEventListener("click", () => show($("message-sheet"), false));
$("message-form")?.addEventListener("submit", sendMessage);
// Every keystroke is kept as that friend's draft, so leaving the chat loses nothing.
$("message-input")?.addEventListener("input", (event) => {
  if (!messagePeer) return;
  const key = String(messagePeer.user_id);
  if (event.target.value) messageDrafts.set(key, event.target.value);
  else messageDrafts.delete(key);
});
$("message-verify")?.addEventListener("click", () => {
  if (!messagePeer || !messageSafety) return;
  saveVerifiedPeer(messagePeer.user_id, messageSafety);
  renderMessageSafety();
  $("message-status").textContent = "Safety number verified on this device.";
});
// A signal that arrives during a refresh is queued and answered once it ends, so no
// change is lost.
let messagePollQueued = false;
async function pollMessages() {
  if (messagePollBusy) {
    messagePollQueued = true;
    return;
  }
  if (!state.user || state.user.must_change_password || state.friendshipCount === 0 || document.hidden)
    return;
  messagePollBusy = true;
  try {
    await refreshMessages();
    if (messagePeer && !$("message-sheet").classList.contains("hidden")) {
      await loadMessageThread(messagePeer.user_id);
    }
  } catch (_) {
    // A transient failure must not break the next signal or tick.
  } finally {
    messagePollBusy = false;
    if (messagePollQueued) {
      messagePollQueued = false;
      pollMessages();
    }
  }
}

// Friend requests, shares and friend locations change on other devices. The
// native client re-fetches them on a 30 s loop; do the same while the page is
// visible so friend pins and incoming requests do not stay stale until reload.
const SOCIAL_POLL_MS = 30_000;
let socialPollBusy = false;

let socialPollQueued = false;
async function pollSocial() {
  if (socialPollBusy) {
    socialPollQueued = true;
    return;
  }
  if (!state.user || state.user.must_change_password || document.hidden) return;
  socialPollBusy = true;
  const userId = state.user.id;
  try {
    const [friendships, shares, locations] = await Promise.all([
      api("/api/v1/friendships/"),
      api("/api/v1/locations/shares"),
      api("/api/v1/locations/friends"),
    ]);
    // Signed out (or into another account) while the requests were in flight.
    if (state.user?.id !== userId) return;
    const friends = Array.isArray(friendships) ? friendships : [];
    // Friend rows show location freshness, so update locations first.
    state.locations = Array.isArray(locations) ? locations : [];
    // Rebuilding a list drops keyboard focus from its buttons; leave a list
    // the user is working in for the next tick.
    if (!$("friends-list").contains(document.activeElement)) renderFriends(friends);
    if (!$("shares-list").contains(document.activeElement)) {
      renderShares(Array.isArray(shares) ? shares : [], friends);
    }
    renderLocations(state.locations);
    mapApi?.setFriendMarkers(state.layers.friends ? state.locations : []);
  } catch (_) {
    // Offline or a transient failure: keep what is on screen.
  } finally {
    socialPollBusy = false;
    if (socialPollQueued) {
      socialPollQueued = false;
      pollSocial();
    }
  }
}

// Live updates (ADR 0030). The server signals when a thread, or the friends and locations
// you can see, change; each signal fetches that data again, so nothing is polled while a
// stream is open. The timers below are the fallback for while a stream is down.
const LIVE_RETRY_MS = 30_000;
const liveSources = { messages: null, locations: null };
const liveOpen = { messages: false, locations: false };
const liveRetryAt = { messages: 0, locations: 0 };
let liveUserId = null;

function closeLiveStreams() {
  for (const channel of Object.keys(liveSources)) {
    liveSources[channel]?.close();
    liveSources[channel] = null;
    liveOpen[channel] = false;
  }
  liveUserId = null;
}

function openLiveStream(channel) {
  if (typeof EventSource !== "function") return;
  // Same origin, so the session cookie is sent with the request.
  const source = new EventSource(`/api/v1/${channel}/stream`);
  liveSources[channel] = source;
  source.addEventListener(channel, () => {
    if (channel === "messages") pollMessages();
    else pollSocial();
  });
  // The stream missed signals: fetch everything.
  source.addEventListener("resync", pollAll);
  source.onopen = () => {
    liveOpen[channel] = true;
    // Signals sent while the stream was down are not replayed, so catch up now.
    pollAll();
  };
  source.onerror = () => {
    liveOpen[channel] = false;
    if (source.readyState === EventSource.CLOSED) {
      // The server refused the stream, for example because the session ended. Try later.
      source.close();
      liveSources[channel] = null;
      liveRetryAt[channel] = Date.now() + LIVE_RETRY_MS;
    }
  };
}

function ensureLiveStreams() {
  const signedIn = Boolean(state.user) && !state.user.must_change_password;
  if (!signedIn) {
    closeLiveStreams();
    return;
  }
  if (liveUserId !== state.user.id) {
    // Another account signed in: its streams must not carry this account's signals.
    closeLiveStreams();
    liveUserId = state.user.id;
  }
  for (const channel of Object.keys(liveSources)) {
    if (!liveSources[channel] && Date.now() >= liveRetryAt[channel]) openLiveStream(channel);
  }
}

// Timers: the fallback while a stream is down. The five-second one also opens streams.
setInterval(() => {
  ensureLiveStreams();
  if (!liveOpen.messages) pollMessages();
}, 5_000);
setInterval(() => {
  if (!liveOpen.locations) pollSocial();
}, SOCIAL_POLL_MS);
function pollAll() {
  ensureLiveStreams();
  pollMessages();
  pollSocial();
}
document.addEventListener("visibilitychange", () => {
  if (!document.hidden) pollAll();
});
window.addEventListener("online", pollAll);

async function anonymousSignIn() {
  if (authBusy) return;
  authBusy = true;
  $("anonymous").disabled = true;
  try {
    const res = await fetch("/api/v1/auth/anonymous", {
      method: "POST",
      headers: { "Content-Type": "application/json", Accept: "application/json" },
      credentials: "include",
      body: JSON.stringify({ device_name: "Web browser" }),
    });
    const body = await res.json().catch(() => ({}));
    if (!res.ok) throw new Error(body?.error?.message || `Anonymous sign-in failed (HTTP ${res.status})`);
    captureCsrf(res, body);
    state.user = body.user;
    recoveryDialog.open(body.recovery_code);
    await enterApp();
    setStatus("Anonymous account created. Save the recovery code.");
  } catch (err) {
    setStatus(err.message, true);
  } finally {
    authBusy = false;
    $("anonymous").disabled = false;
  }
}

async function recoverAccount(code) {
  if (authBusy) return;
  authBusy = true;
  try {
    const res = await fetch("/api/v1/auth/anonymous/recover", {
      method: "POST",
      headers: { "Content-Type": "application/json", Accept: "application/json" },
      credentials: "include",
      body: JSON.stringify({ recovery_code: code }),
    });
    const body = await res.json().catch(() => ({}));
    if (!res.ok) throw new Error(body?.error?.message || `Recovery failed (HTTP ${res.status})`);
    captureCsrf(res, body);
    state.user = body.user;
    recoveryDialog.open(body.recovery_code);
    await enterApp();
    setStatus("Account recovered. The previous code is no longer valid.");
  } catch (err) {
    setStatus(err.message, true);
  } finally {
    authBusy = false;
    $("recover-code").value = "";
  }
}

async function revokeSession(id, isCurrent) {
  try {
    await api(`/api/v1/auth/sessions/${encodeURIComponent(id)}`, { method: "DELETE" });
    if (isCurrent) {
      await logout();
      return;
    }
    setStatus("Session revoked.");
    await refresh();
  } catch (e) {
    setStatus(e.message, true);
  }
}

async function logoutAll() {
  try {
    await api("/api/v1/auth/logout-all", { method: "POST" });
  } catch (_) {
    // local state is cleared regardless
  }
  resetToLogin();
  setStatus("Signed out on every device.");
}

// ---------------------------------------------------------------------------
// Crash capture: latest uncaught error, sent only when the user asks.
// ---------------------------------------------------------------------------
let lastCrash = null;
let crashSentFor = null;
const crashShownFor = new Set();

function crashSignature(error) {
  return `${error.name || "Error"}: ${error.message || ""}`.slice(0, 240);
}

function sanitizeCrashText(value) {
  return String(value || "")
    .replace(/\b[a-z][a-z0-9+.-]*:\/\/\S+/gi, "[url]")
    .replace(
      /\b(token|password|secret|csrf|session|cookie|authorization)[=:]\s*\S+/gi,
      "$1=[redacted]",
    )
    .replace(/\s+/g, " ")
    .trim()
    .slice(0, 2000);
}

function showCrash(error) {
  const signature = crashSignature(error);
  if (crashShownFor.has(signature)) return;
  crashShownFor.add(signature);
  lastCrash = {
    signature,
    message: sanitizeCrashText(
      `${error.name || "Error"}: ${error.message || "Unknown error"}\n${(error.stack || "")
        .split("\n")
        .slice(0, 10)
        .join("\n")}`,
    ),
  };
  show($("crash-banner"), true);
}

async function sendCrash() {
  if (!lastCrash || crashSentFor === lastCrash.signature) return;
  crashSentFor = lastCrash.signature;
  const headers = { "Content-Type": "application/json", Accept: "application/json" };
  if (state.csrf) headers["X-CSRF-Token"] = state.csrf;
  try {
    const res = await fetch("/api/v1/diagnostics/report", {
      method: "POST",
      headers,
      credentials: "include",
      body: JSON.stringify({ category: "crash", message: lastCrash.message, platform: "web" }),
    });
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    setStatus("Crash report sent. Thank you.");
  } catch (err) {
    crashSentFor = null;
    setStatus(`Could not send the report: ${err.message}`, true);
  } finally {
    show($("crash-banner"), false);
    lastCrash = null;
  }
}

window.addEventListener("error", (event) => {
  if (event.error) showCrash(event.error);
});
window.addEventListener("unhandledrejection", (event) => {
  const reason = event.reason;
  showCrash(reason instanceof Error ? reason : new Error(String(reason)));
});
window.addEventListener("resize", () => mapApi?.resize?.());

// ---------------------------------------------------------------------------
// MapLibre/PMTiles map adapter (same-origin assets; app/map.js owns the map)
// ---------------------------------------------------------------------------
let mapApi = null;
let mapPromise = null;
let nav = null;
let adminConsole = null;
let sharing = null;
let measureMode = false;
let measurePoints = [];
let mapMenuPoint = null;

function canAdmin() {
  return ["admin", "administrator"].includes(state.user?.role);
}

function updateAdminTab() {
  show($("admin-tab"), canAdmin());
  if (!canAdmin()) adminConsole?.close();
}

function ensureAdminConsole() {
  if (!adminConsole) {
    adminConsole = createAdminConsole({
      api,
      setStatus,
      getUser: () => state.user,
    });
  }
  return adminConsole;
}

function ensureMap() {
  if (mapApi) return Promise.resolve(mapApi);
  if (!mapPromise) {
    mapPromise = createAppMap().catch((error) => {
      mapPromise = null;
      throw error;
    });
  }
  return mapPromise;
}

let locationPrompted = false;

/**
 * Ask for geolocation once after sign-in when the browser has not decided.
 * Automatic failures stay quiet; the crosshair is the explicit retry.
 */
async function promptLocationOnce(map) {
  if (locationPrompted) return;
  locationPrompted = true;
  try {
    const status = await navigator.permissions?.query?.({ name: "geolocation" });
    if (status?.state === "denied") return;
  } catch (_) {
    // Permission API unavailable; let getCurrentPosition decide.
  }
  try {
    await map.locate();
  } catch (_) {
    // Denied or timed out: no nag on the automatic attempt.
  }
}

function pinNoteAt(point) {
  const lat = Number(point?.lat);
  const lon = Number(point?.lon);
  if (!Number.isFinite(lat) || !Number.isFinite(lon)) return;
  pendingNotePoint = { lat, lon };
  mapApi?.setSelectedPlace({ latitude: lat, longitude: lon, label: "New note" });
  setDrawer(true, false);
  setActiveTab("today");
  $("today-card")?.scrollIntoView({ block: "start" });
  setStatus(`Note pinned at ${lat.toFixed(5)}, ${lon.toFixed(5)}. Write the note below.`);
  $("note-message")?.focus();
}

function hideMapMenu() {
  $("map-menu")?.classList.add("hidden");
}

/** Right-click / long-press actions for the point under the pointer. */
function showMapMenu(point) {
  const lat = Number(point?.lat);
  const lon = Number(point?.lon);
  if (!Number.isFinite(lat) || !Number.isFinite(lon)) return;
  mapMenuPoint = { lat, lon };
  const menu = $("map-menu");
  if (!menu) return;
  let x = Number(point.x);
  let y = Number(point.y);
  if (!Number.isFinite(x) || !Number.isFinite(y)) {
    const live = mapApi?.getMap?.();
    const canvas = live?.getCanvas?.();
    if (live && canvas) {
      const projected = live.project([lon, lat]);
      const rect = canvas.getBoundingClientRect();
      x = rect.left + projected.x;
      y = rect.top + projected.y;
    } else {
      x = window.innerWidth / 2;
      y = window.innerHeight / 2;
    }
  }
  const narrow = window.matchMedia?.("(max-width: 980px)").matches;
  menu.style.left = narrow ? "" : `${Math.max(8, Math.min(x, window.innerWidth - 236))}px`;
  menu.style.top = narrow ? "" : `${Math.max(64, Math.min(y, window.innerHeight - 230))}px`;
  menu.classList.remove("hidden");
  menu.querySelector("button")?.focus();
}

function updateMeasureHud() {
  const text = $("measure-text");
  if (!text) return;
  const total = lineLengthMeters(measurePoints);
  const count = measurePoints.length;
  text.textContent = count
    ? `${formatDistance(total)} · ${count} ${count === 1 ? "point" : "points"}`
    : "Click the map to measure";
}

function startMeasure(point) {
  const lat = Number(point?.lat);
  const lon = Number(point?.lon);
  measureMode = true;
  measurePoints =
    Number.isFinite(lat) && Number.isFinite(lon) ? [[lat, lon]] : [];
  mapApi?.setMeasurePoints(measurePoints);
  updateMeasureHud();
  show($("measure-hud"), true);
  hideMapMenu();
  setStatus("Measuring. Click the map to add points.");
}

function addMeasurePoint(point) {
  const lat = Number(point?.lat);
  const lon = Number(point?.lon);
  if (!Number.isFinite(lat) || !Number.isFinite(lon)) return;
  measurePoints.push([lat, lon]);
  mapApi?.setMeasurePoints(measurePoints);
  updateMeasureHud();
}

function stopMeasure(clear = true) {
  measureMode = false;
  if (clear) {
    measurePoints = [];
    mapApi?.clearMeasure();
  }
  updateMeasureHud();
  show($("measure-hud"), false);
}

async function createAppMap() {
  // Basemap: a pack installed on this device, else the copy kept on this server.
  const pmtilesUrl = (await installedPmtilesUrl()) || (await serverPackUrl());
  const theme = document.documentElement.dataset.theme === "dark" ? "dark" : "light";
  mapApi = createMap({
    element: $("map"),
    center: [state.map.lat, state.map.lon],
    zoom: state.map.zoom,
    theme,
    onClick: (point) => {
      if (measureMode) addMeasurePoint(point);
      else nav?.onMapClick(point);
    },
    onLongPress: (point) => showMapMenu(point),
    onContextMenu: (point) => showMapMenu(point),
    onFollowChange: (following) => syncLocateButton(following),
    onLoad: (api) => {
      api.setNoteMarkers(state.notes, (note) => showNote(note));
      if (state.trailVisible) api.drawTrail(state.history);
    },
    ...(pmtilesUrl ? { pmtilesUrl } : {}),
  });
  nav = initNavigation({
    mapApi,
    setStatus,
    getUserId: () => state.user?.id ?? "anon",
    checkIn: checkInAtPlace,
  });
  return mapApi;
}

const SERVER_PACK_URL = "/map/packs/moldova/moldova.pmtiles";
let serverPackCheck = null;

/**
 * The Moldova basemap kept on this server. Only a copy served from disk counts:
 * the server marks it `X-Pinpoint-Pack-Source: local`. An upstream-proxied copy
 * is refused, because each tile would then be fetched from the release host and
 * reveal the viewed area to it. Resolves to the URL or null, once per page.
 */
function serverPackUrl() {
  if (!serverPackCheck) {
    serverPackCheck = fetch(SERVER_PACK_URL, {
      method: "HEAD",
      cache: "no-store",
      credentials: "same-origin",
    })
      .then((res) => res.ok && res.headers.get("X-Pinpoint-Pack-Source") === "local")
      .catch(() => false);
  }
  return serverPackCheck.then((local) => (local ? SERVER_PACK_URL : null));
}

async function installedPmtilesUrl() {
  try {
    const { listPacks, openPack } = await import("./offline.js");
    const packs = await listPacks();
    const pack = packs.find((entry) => entry.id === "moldova") || packs[0];
    if (!pack) return null;
    const opened = await openPack(pack.id);
    return opened?.pmtilesUrl || null;
  } catch (error) {
    console.info(
      "[pinpoint] no installed offline map pack; using the fixture",
      error?.message || String(error),
    );
    return null;
  }
}

function updateMap() {
  ensureMap()
    .then((map) => {
      map.setFriendMarkers(state.layers.friends ? state.locations : []);
      map.setNoteMarkers(state.layers.notes ? state.notes : [], (note) => showNote(note));
      if (state.trailVisible) map.drawTrail(state.history);
      else map.clearTrail();
      renderBasemap();
      if (state.user) promptLocationOnce(map);
    })
    .catch(() => {});
}

async function registerOfflineWorker() {
  if (!("serviceWorker" in navigator)) return false;
  try {
    await navigator.serviceWorker.register("/sw.js");
    await navigator.serviceWorker.ready;
    return true;
  } catch (error) {
    console.info(
      "[pinpoint] offline worker unavailable",
      error?.message || String(error),
    );
    return false;
  }
}

async function refreshOfflineBanner() {
  const banner = $("offline-map-banner");
  if (!banner) return;
  // A failed listing keeps the download offered: it may still work, for example before
  // the service worker is active.
  let state = offlineBannerState([], { listFailed: true });
  try {
    const { listPacks } = await import("./offline.js");
    state = offlineBannerState(await listPacks());
  } catch (error) {
    console.info("[pinpoint] offline pack list unavailable", error?.message || error);
  }
  banner.classList.remove("hidden");
  $("offline-map-status").textContent = state.status;
  $("offline-map-download").hidden = !state.showDownload;
  $("offline-map-remove").hidden = !state.showRemove;
  await updateMapEmptyState();
}

// Removes the installed Moldova pack from this device. The page reloads afterwards, so the
// map and search stop using the removed files.
async function removeOfflineMap() {
  if (!window.confirm("Remove the offline Moldova map from this device? You can download it again later.")) {
    return;
  }
  const button = $("offline-map-remove");
  const status = $("offline-map-status");
  button.disabled = true;
  status.textContent = "Removing the Moldova map…";
  try {
    const { deletePack } = await import("./offline.js");
    const removed = await deletePack("moldova");
    if (!removed) throw new Error("the map could not be removed");
    status.textContent = "Moldova map removed; reloading…";
    location.reload();
  } catch (error) {
    status.textContent = `Could not remove the map: ${error?.message || error}`;
    button.disabled = false;
  }
}

async function downloadOfflineMap() {
  const button = $("offline-map-download");
  const status = $("offline-map-status");
  button.disabled = true;
  status.textContent = "Fetching the pack manifest…";
  try {
    await registerOfflineWorker();
    const { downloadPack } = await import("./offline.js");
    const installed = await downloadPack("/offline/packs/moldova/manifest.json", {
      onProgress: (progress) => {
        const percent = Number.isFinite(progress?.percent)
          ? ` ${Math.round(progress.percent)}%`
          : "";
        status.textContent = `${progress?.phase || "Downloading"}${percent}`;
      },
    });
    status.textContent = `${installed.name || installed.id} installed; reloading…`;
    location.reload();
  } catch (error) {
    status.textContent = `Download failed: ${error?.message || error}`;
    button.disabled = false;
  }
}

// ---------------------------------------------------------------------------
// Actions
// ---------------------------------------------------------------------------
async function respond(id, action) {
  try {
    await api(`/api/v1/friendships/${id}/respond`, { method: "POST", body: { action } });
    setStatus(`Friendship ${action}ed.`);
    await refresh();
  } catch (e) {
    setStatus(e.message, true);
  }
}

async function toggleShare(id, isActive) {
  try {
    await api(`/api/v1/locations/shares/${id}`, { method: "PATCH", body: { is_active: isActive } });
    await refresh();
  } catch (e) {
    setStatus(e.message, true);
  }
}

async function revokeShare(share) {
  // One tap on a row must not end the share: ask first, as the share sheet does.
  if (!window.confirm("Stop sharing this location? Your friend stops seeing it now. You can start sharing again later.")) return;
  try {
    await api(`/api/v1/locations/shares/${share.id}`, { method: "DELETE" });
    setStatus("Sharing stopped.");
    await refresh();
    offerShareUndo(share);
  } catch (e) {
    setStatus(e.message, true);
  }
}

// After a stop, the person has five seconds to undo it. A stopped share starts again with the
// same friend, direction, precision, label and pause state, so the undo creates it again. A share
// that has already run out cannot be undone, and no undo is offered for it.
function offerShareUndo(share) {
  const expiry = share.expires_at ? Date.parse(share.expires_at) : NaN;
  if (Number.isFinite(expiry) && expiry <= Date.now()) return;
  const undo = document.createElement("button");
  undo.type = "button";
  undo.className = "secondary";
  undo.textContent = "Undo";
  const remove = () => undo.remove();
  const timer = window.setTimeout(remove, 5000);
  undo.addEventListener("click", async () => {
    window.clearTimeout(timer);
    remove();
    const body = {
      friendship_id: share.friendship_id,
      direction: share.direction,
      precision_level: share.precision_level,
      is_active: share.is_active !== false,
    };
    if (share.label) body.label = share.label;
    if (share.expires_at) body.expires_at = share.expires_at;
    try {
      await api("/api/v1/locations/shares", { method: "POST", body });
      setStatus("Sharing started again.");
      await refresh();
    } catch (e) {
      setStatus(e.message, true);
    }
  });
  $("status").append(" ", undo);
}

async function publish(lat, lon, accuracy = 10) {
  const note = $("publish-status");
  try {
    await api("/api/v1/locations/me", { method: "POST", body: { latitude: lat, longitude: lon, accuracy } });
    setStatus("Location published.");
    if (note) {
      const time = new Date().toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
      note.textContent = `Shared at ${time} (±${Math.round(accuracy)} m).`;
    }
    state.map.lat = lat;
    state.map.lon = lon;
    await refresh();
  } catch (e) {
    if (note) note.textContent = e.message;
    setStatus(e.message, true);
  }
}

/** GPS accuracy as the server accepts it: whole metres, 1 m to 100 km. */
function publishAccuracy(meters) {
  const value = Number(meters);
  if (!Number.isFinite(value)) return 10;
  return Math.min(100_000, Math.max(1, Math.round(value)));
}

async function publishCurrentLocation() {
  const button = $("publish-gps");
  const note = $("publish-status");
  if (button) button.disabled = true;
  if (note) note.textContent = "Finding your location…";
  try {
    const map = await ensureMap();
    const fix = await map.locate();
    await publish(fix.lat, fix.lon, publishAccuracy(fix.accuracy));
  } catch (err) {
    if (note) note.textContent = err.message;
    setStatus(err.message, true);
  } finally {
    if (button) button.disabled = false;
  }
}

async function sendFriendRequest(username) {
  const handle = String(username || "").trim().replace(/^@/, "");
  if (!handle) {
    setStatus("Enter a username.", true);
    return;
  }
  try {
    const found = await api(`/api/v1/users/lookup?username=${encodeURIComponent(handle)}`);
    if (found?.is_self) {
      setStatus("That is your own username.", true);
      return;
    }
    if (found?.friendship_status === "accepted") {
      setStatus(`@${handle} is already a friend.`);
      return;
    }
    if (found?.friendship_status === "pending") {
      setStatus(`A request with @${handle} is already pending.`);
      return;
    }
    await api("/api/v1/friendships/", { method: "POST", body: { receiver_username: handle } });
    setStatus(`Friend request sent to @${handle}.`);
    // The request now shows in the list; clear the field for the next one.
    const field = $("friend-username");
    if (field) field.value = "";
    await refresh();
  } catch (e) {
    setStatus(e.message, true);
  }
}

// ---------------------------------------------------------------------------
// Wiring
// ---------------------------------------------------------------------------
$("login-form").addEventListener("submit", async (e) => {
  e.preventDefault();
  try {
    await login(
      $("login-email").value.trim(),
      $("login-password").value,
      $("login-totp").value.trim(),
    );
    setStatus("");
  } catch (err) {
    setStatus(err.message, true);
  }
});

$("register-form").addEventListener("submit", async (e) => {
  e.preventDefault();
  const password = $("register-password").value;
  if (passwordTooShort(password)) {
    setStatus("Password must be at least 8 characters.", true);
    return;
  }
  try {
    await register(
      $("register-email").value.trim(),
      password,
      $("register-name").value.trim(),
    );
    setStatus("Account created.");
  } catch (err) {
    setStatus(err.message, true);
  }
});

$("register-toggle").addEventListener("click", () => {
  show($("login-form"), false);
  show($("register-form"), true);
});
$("login-toggle").addEventListener("click", () => {
  show($("register-form"), false);
  show($("login-form"), true);
});

$("anonymous").addEventListener("click", anonymousSignIn);
$("recover-toggle").addEventListener("click", () => {
  show($("login-form"), false);
  show($("register-form"), false);
  show($("recover-form"), true);
});
$("recover-cancel").addEventListener("click", () => {
  show($("recover-form"), false);
  show($("login-form"), true);
  $("recover-code").value = "";
});
$("recover-form").addEventListener("submit", async (e) => {
  e.preventDefault();
  await recoverAccount($("recover-code").value.trim());
});
// Password reset by emailed code, from the sign-in screen. The steps and the requests live in
// password-reset.js; this part only shows the right form.
const SIGN_IN_FORMS = ["login-form", "register-form", "recover-form", "reset-request-form", "reset-confirm-form"];

function showSignInForm(id) {
  for (const form of SIGN_IN_FORMS) show($(form), form === id);
}

function showResetRequest() {
  showSignInForm("reset-request-form");
  $("reset-email").value = $("login-email").value.trim();
  $("reset-email").focus();
}

function showResetConfirm(note) {
  showSignInForm("reset-confirm-form");
  $("reset-note").textContent = note;
  $("reset-code").value = "";
  $("reset-new-password").value = "";
  $("reset-confirm-password").value = "";
  $("reset-totp").value = "";
  $("reset-code").focus();
}

function showSignIn() {
  passwordReset.forget();
  $("reset-new-password").value = "";
  $("reset-confirm-password").value = "";
  showSignInForm("login-form");
}

async function requestPasswordReset(event) {
  event.preventDefault();
  const email = $("reset-email").value.trim().toLowerCase();
  if (!email) {
    setStatus("Enter the email address on your account.", true);
    return;
  }
  try {
    await passwordReset.request(email);
    showResetConfirm(
      "If that address belongs to an account that can reset by email, a six-digit code is on its way to it. It expires in 15 minutes.",
    );
    setStatus("Check the inbox for the code.");
  } catch (err) {
    setStatus(err.message, true);
  }
}

async function resendResetCode() {
  const email = passwordReset.address;
  if (!email) {
    showResetRequest();
    return;
  }
  try {
    await passwordReset.request(email);
    showResetConfirm(
      "A new six-digit code is on its way, if that address can receive mail. It expires in 15 minutes.",
    );
    setStatus("Check the inbox for the new code.");
  } catch (err) {
    setStatus(err.message, true);
  }
}

async function confirmPasswordReset(event) {
  event.preventDefault();
  const code = $("reset-code").value.trim();
  const newPassword = $("reset-new-password").value;
  const confirmPassword = $("reset-confirm-password").value;
  const totp = $("reset-totp").value.trim();
  if (!/^\d{6}$/.test(code)) {
    setStatus("Enter the six-digit code.", true);
    return;
  }
  if (passwordTooShort(newPassword)) {
    setStatus("Password must be at least 8 characters.", true);
    return;
  }
  if (newPassword !== confirmPassword) {
    setStatus("New passwords do not match.", true);
    return;
  }
  try {
    const answer = await passwordReset.confirm({
      code,
      newPassword,
      confirmPassword,
      totp: totp || undefined,
    });
    showSignIn();
    $("login-password").value = "";
    setStatus(answer?.message || "Password changed. Sign in with the new password.");
  } catch (err) {
    // The code stays in its field, so a typo can be fixed. The new passwords are cleared.
    $("reset-new-password").value = "";
    $("reset-confirm-password").value = "";
    setStatus(err.message, true);
  }
}

$("reset-toggle")?.addEventListener("click", showResetRequest);
$("reset-request-form").addEventListener("submit", requestPasswordReset);
$("reset-confirm-form").addEventListener("submit", confirmPasswordReset);
$("reset-cancel").addEventListener("click", showSignIn);
$("reset-back").addEventListener("click", showSignIn);
$("reset-resend").addEventListener("click", resendResetCode);
recoveryDialog.bind();

// Persistent SOS on the map. It opens the Emergency alert card in People and asks
// the two-step question there; nothing is sent from the map itself.
$("map-sos")?.addEventListener("click", () => {
  setScreen("friends");
  setDrawer(true);
  sosCard.ask();
  $("sos-card")?.scrollIntoView({ block: "center" });
});

$("logout").addEventListener("click", logout);

// Account menu (avatar at the end of the command bar). A <details> element:
// it closes after any choice, on Escape and on a click anywhere else.
const accountMenu = $("session-bar");
function closeAccountMenu() {
  if (accountMenu?.open) accountMenu.open = false;
}
accountMenu?.querySelector(".account-menu-panel")?.addEventListener("click", (event) => {
  if (event.target.closest("button")) closeAccountMenu();
});
document.addEventListener("click", (event) => {
  if (accountMenu?.open && !accountMenu.contains(event.target)) closeAccountMenu();
});
document.addEventListener("keydown", (event) => {
  if (event.key === "Escape" && accountMenu?.open) {
    closeAccountMenu();
    accountMenu.querySelector("summary")?.focus();
    // The open menu is the topmost surface: don't also close the drawer.
    event.preventDefault();
  }
});
$("account-open")?.addEventListener("click", () => {
  setScreen("account");
  setDrawer(true);
  // The session list is only fetched by refresh(). Refresh on open so a device
  // that signed in after the last refresh shows up here, with its Revoke button.
  refresh();
});
$("logout-all").addEventListener("click", logoutAll);

$("admin-tab").addEventListener("click", () => ensureAdminConsole().open("overview"));
$("admin-close").addEventListener("click", () => adminConsole?.close());
document.addEventListener("keydown", (e) => {
  if (e.key === "Escape" && !$("admin-panel").classList.contains("hidden")) {
    adminConsole?.close();
    e.preventDefault();
  }
});

$("publish-form").addEventListener("submit", async (e) => {
  e.preventDefault();
  const lat = Number($("publish-lat").value);
  const lon = Number($("publish-lon").value);
  if (!Number.isFinite(lat) || !Number.isFinite(lon)) {
    setStatus("Enter a valid latitude and longitude.", true);
    return;
  }
  await publish(lat, lon);
});

$("publish-gps")?.addEventListener("click", publishCurrentLocation);
// "Enter coordinates instead": a real button (reachable inside the narrow
// drawer's focus trap) that shows the latitude/longitude form.
$("publish-manual-toggle")?.addEventListener("click", (event) => {
  const open = event.currentTarget.getAttribute("aria-expanded") !== "true";
  event.currentTarget.setAttribute("aria-expanded", String(open));
  show($("publish-form"), open);
  if (open) $("publish-lat")?.focus();
});

sosCard.bind();

$("friend-form").addEventListener("submit", async (e) => {
  e.preventDefault();
  await sendFriendRequest($("friend-username").value.trim());
});

$("diagnostic-form").addEventListener("submit", async (e) => {
  e.preventDefault();
  const message = $("diagnostic-message").value.trim();
  if (!message) return;
  try {
    const report = await api("/api/v1/diagnostics/report", {
      method: "POST",
      body: {
        category: $("diagnostic-category").value,
        message,
        platform: "web",
      },
    });
    $("diagnostic-message").value = "";
    setStatus(`Report #${report.id} sent. Thank you.`);
  } catch (err) {
    setStatus(err.message, true);
  }
});

// The crosshair toggles follow: the first press finds the dot and keeps the
// camera on it, a press while following stops that (the dot stays live for
// route guidance). A drag over the map also stops the camera following.
let locateUnwatch = null;

function syncLocateButton(following) {
  const btn = $("locate-button");
  if (!btn) return;
  btn.setAttribute("aria-pressed", String(Boolean(following)));
  const label = following ? "Stop following my location" : "Locate me and follow";
  btn.setAttribute("aria-label", label);
  btn.title = label;
}

function startLocateFollow(map) {
  locateUnwatch?.();
  locateUnwatch = map.watchSelf({
    onError: (err, { fatal } = {}) => {
      // Only a refused permission ends following; other errors pass and the
      // device keeps reporting.
      if (fatal) {
        locateUnwatch = null;
        map.setCameraFollow(false);
        syncLocateButton(false);
      }
      setStatus(err.message, true);
    },
  });
  map.setCameraFollow(true);
  syncLocateButton(true);
}

function stopLocateFollow(map) {
  locateUnwatch?.();
  locateUnwatch = null;
  map.setCameraFollow(false);
  syncLocateButton(false);
}

$("locate-button").addEventListener("click", async () => {
  try {
    const map = await ensureMap();
    if (map.isCameraFollowing()) {
      stopLocateFollow(map);
      setStatus("Stopped following your location.");
      return;
    }
    const fix = await map.locate();
    startLocateFollow(map);
    setStatus(`Following you at ${fix.lat.toFixed(5)}, ${fix.lon.toFixed(5)}. Drag the map to look around.`);
  } catch (err) {
    setStatus(err.message, true);
  }
});

$("map-menu")?.addEventListener("click", (event) => {
  const action = event.target.closest("[data-map-action]")?.dataset.mapAction;
  if (!action || !mapMenuPoint) return;
  const point = mapMenuPoint;
  hideMapMenu();
  if (action === "from") {
    nav?.routeFrom(point);
  } else if (action === "to") {
    nav?.openRouteFor({
      latitude: point.lat,
      longitude: point.lon,
      short_name: "Dropped pin",
      display_name: "Dropped pin",
    });
  } else if (action === "measure") {
    startMeasure(point);
  } else if (action === "note") {
    pinNoteAt(point);
  } else if (action === "copy") {
    const text = `${point.lat.toFixed(5)}, ${point.lon.toFixed(5)}`;
    const write = navigator.clipboard?.writeText(text);
    if (write) {
      write.then(
        () => setStatus("Coordinates copied."),
        () => setStatus("Could not copy coordinates.", true),
      );
    } else {
      setStatus("Clipboard is unavailable.", true);
    }
  }
});

$("measure-undo")?.addEventListener("click", () => {
  measurePoints.pop();
  mapApi?.setMeasurePoints(measurePoints);
  updateMeasureHud();
  if (!measurePoints.length) stopMeasure(true);
});
$("measure-clear")?.addEventListener("click", () => stopMeasure(true));

// A pointer anywhere outside the menu dismisses it; the map's own contextmenu
// then opens a fresh one at the new point.
document.addEventListener("pointerdown", (event) => {
  const menu = $("map-menu");
  if (menu && !menu.classList.contains("hidden") && !menu.contains(event.target)) {
    hideMapMenu();
  }
});

const drawer = $("social-drawer");
const drawerToggle = $("drawer-toggle");
const drawerHead = drawer.querySelector(".drawer-head");
const FOCUSABLE_SELECTOR =
  'a[href], button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';
const tabs = [...document.querySelectorAll(".tab-bar [data-tab]")];
const TAB_META = {
  friends: { eyebrow: "People", title: "People" },
  chats: { eyebrow: "Messages", title: "Chats" },
  sharing: { eyebrow: "Consent", title: "Sharing" },
  today: { eyebrow: "Your trail", title: "Today" },
  account: { eyebrow: "Settings", title: "Account" },
};
const SHEET_IDS = ["place-sheet", "share-sheet", "route-panel", "message-sheet"];
let drawerCloseTimer = null;
let drawerInerted = [];

/** Inert the page around the narrow sheet, but keep overlays above it usable. */
function setDrawerIsolation(on) {
  for (const el of drawerInerted) el.inert = false;
  drawerInerted = [];
  if (!on) return;
  const isolate = (el) => {
    if (!el.inert) {
      el.inert = true;
      drawerInerted.push(el);
    }
  };
  for (let node = drawer; node !== document.body && node.parentElement; node = node.parentElement) {
    for (const sibling of node.parentElement.children) {
      if (sibling === node || sibling.matches(".side-panel")) continue;
      if (sibling.id === "map") {
        // Keep the map surface clickable to dismiss; its controls are behind.
        for (const child of sibling.children) isolate(child);
      } else {
        isolate(sibling);
      }
    }
  }
}

/** Each tab is its own screen; only its cards are rendered. */
function setScreen(name) {
  const meta = TAB_META[name];
  if (!meta) return;
  drawer.dataset.screen = name;
  const eyebrow = $("drawer-eyebrow");
  if (eyebrow) eyebrow.textContent = meta.eyebrow;
  const title = $("drawer-title");
  if (title) title.textContent = meta.title;
  drawer.scrollTop = 0;
  setActiveTab(name);
  if (name === "account") renderServices();
}

// Account → Services: what the app can reach right now (services.js).
let servicesBusy = false;
async function renderServices() {
  const list = $("services-list");
  if (!list || servicesBusy) return;
  servicesBusy = true;
  try {
    const rows = await collectServiceStatus({
      listPacks: async () => (await import("./offline.js")).listPacks(),
      onlineMap: Boolean($("online-map-toggle")?.checked),
      online: navigator.onLine !== false,
    });
    list.innerHTML = "";
    for (const row of rows) {
      const li = document.createElement("li");
      li.className = `service service-${row.state}`;
      const dot = document.createElement("span");
      dot.className = "service-dot";
      dot.setAttribute("aria-hidden", "true");
      const text = document.createElement("span");
      text.className = "service-text";
      const name = document.createElement("strong");
      name.textContent = row.name;
      const detail = document.createElement("span");
      detail.className = "muted small";
      detail.textContent = row.detail;
      text.append(name, detail);
      li.append(dot, text);
      list.appendChild(li);
    }
  } finally {
    servicesBusy = false;
  }
}
$("services-refresh")?.addEventListener("click", renderServices);
window.addEventListener("online", () => drawer.dataset.screen === "account" && renderServices());
window.addEventListener("offline", () => drawer.dataset.screen === "account" && renderServices());

function setActiveTab(name) {
  for (const button of tabs) {
    const active = button.dataset.tab === name;
    button.classList.toggle("active", active);
    if (active) button.setAttribute("aria-current", "page");
    else button.removeAttribute("aria-current");
  }
}

// A sheet above the narrow drawer replaces it; the drawer owns focus there.
function releaseDrawerForSheet() {
  if (!window.matchMedia("(min-width: 981px)").matches) setDrawer(false);
}

function setDrawer(open, animate = true) {
  const wasOpen = drawer.classList.contains("open");
  const narrow = !window.matchMedia("(min-width: 981px)").matches;
  clearTimeout(drawerCloseTimer);
  drawer.classList.remove("closing");
  if (open) {
    drawer.classList.remove("closed");
    drawer.classList.add("open");
  } else if (animate && drawer.classList.contains("open")) {
    drawer.classList.remove("open");
    drawer.classList.add("closing");
    drawerCloseTimer = setTimeout(() => {
      drawer.classList.add("closed");
      drawer.classList.remove("closing");
    }, 180);
  } else {
    drawer.classList.remove("open");
    drawer.classList.add("closed");
  }
  // Lift the isolation before returning focus; the toggle is inert until then.
  setDrawerIsolation(open && narrow);
  // Keep the closed drawer out of the accessibility tree, and never leave
  // focus on a control that is about to become hidden.
  if (!open && drawer.contains(document.activeElement)) drawerToggle.focus();
  drawer.setAttribute("aria-hidden", String(!open));
  drawerToggle.setAttribute("aria-expanded", String(open));
  // The bottom sheet takes focus so keyboard users land inside it; the wide
  // side column must not steal focus from the toggle.
  if (open && !wasOpen && narrow) {
    $("drawer-close")?.focus();
  }
  if (!open) setActiveTab("map");
  // The drawer changes the map's width on desktop; MapLibre keeps its old
  // canvas size until told to resize.
  requestAnimationFrame(() => mapApi?.resize?.());
}
setDrawer(false);
drawerToggle.addEventListener("click", () => {
  setDrawer(drawerToggle.getAttribute("aria-expanded") !== "true");
});

function drawerFocusables() {
  return [...drawer.querySelectorAll(FOCUSABLE_SELECTOR)].filter(
    (el) => el.getClientRects().length > 0,
  );
}
// Below 981 px the drawer covers the page like a modal sheet; keep Tab inside.
document.addEventListener("keydown", (event) => {
  if (event.key !== "Tab") return;
  if (drawerToggle.getAttribute("aria-expanded") !== "true") return;
  if (window.matchMedia("(min-width: 981px)").matches) return;
  const items = drawerFocusables();
  if (!items.length) return;
  const first = items[0];
  const last = items[items.length - 1];
  const active = document.activeElement;
  if (!drawer.contains(active)) {
    event.preventDefault();
    (event.shiftKey ? last : first).focus();
  } else if (event.shiftKey && active === first) {
    event.preventDefault();
    last.focus();
  } else if (!event.shiftKey && active === last) {
    event.preventDefault();
    first.focus();
  }
});
document.addEventListener("pointerdown", (event) => {
  const target = event.target;
  if (drawerOutsideClickDismisses({
    open: drawerToggle.getAttribute("aria-expanded") === "true",
    inDrawer: drawer.contains(target),
    onToggle: drawerToggle.contains(target),
    inMap: Boolean(target.closest?.("#map")),
  })) {
    setDrawer(false);
  }
});
document.addEventListener("keydown", (event) => {
  const target = event.target;
  const inField =
    target instanceof HTMLElement &&
    (target.matches("input, textarea, select") || target.isContentEditable);
  const blocked =
    !$("admin-panel").classList.contains("hidden") ||
    drawerToggle.getAttribute("aria-expanded") === "true" ||
    SHEET_IDS.some((id) => {
      const el = $(id);
      return el && !el.classList.contains("hidden");
    });
  if (shouldFocusSearch({
    key: event.key,
    inField,
    modifier: event.ctrlKey || event.metaKey || event.altKey,
    blocked,
  })) {
    event.preventDefault();
    $("search-input").focus();
  }
});
document.addEventListener("keydown", (event) => {
  if (event.key !== "Escape" || event.defaultPrevented) return;
  // The admin overlay owns Escape while it is open.
  if (!$("admin-panel").classList.contains("hidden")) return;
  if (!$("map-menu").classList.contains("hidden")) {
    hideMapMenu();
    event.preventDefault();
    return;
  }
  if (measureMode) {
    stopMeasure(true);
    event.preventDefault();
    return;
  }
  if (drawerToggle.getAttribute("aria-expanded") === "true") {
    setDrawer(false);
    drawerToggle.focus();
    event.preventDefault();
  }
});
// A map sheet is the next surface under the drawer and admin overlay.
document.addEventListener("keydown", (event) => {
  if (event.key !== "Escape" || event.defaultPrevented) return;
  if (!$("admin-panel").classList.contains("hidden")) return;
  if (drawerToggle.getAttribute("aria-expanded") === "true") return;
  const sheet = SHEET_IDS.map((id) => $(id)).find(
    (el) => el && !el.classList.contains("hidden"),
  );
  if (!sheet) return;
  const close = sheet.querySelector(".sheet-close");
  if (close) close.click();
  else sheet.classList.add("hidden");
  event.preventDefault();
});

for (const button of tabs) {
  button.addEventListener("click", () => {
    const name = button.dataset.tab;
    if (name === "map") {
      for (const id of SHEET_IDS) $(id).classList.add("hidden");
      setDrawer(false);
      return;
    }
    setScreen(name);
    setDrawer(true);
    // Opening a people screen shows current requests and shares at once.
    if (name === "friends" || name === "sharing") pollSocial();
  });
}

// Drag the sheet by its header; the body keeps its normal scroll.
let dragStartY = 0;
let dragDistance = 0;
let drawerDragging = false;

drawerHead.addEventListener("pointerdown", (event) => {
  if (event.button !== 0 || event.target.closest("button")) return;
  drawerDragging = true;
  dragStartY = event.clientY;
  dragDistance = 0;
  drawer.classList.add("dragging");
  drawerHead.setPointerCapture(event.pointerId);
});
drawerHead.addEventListener("pointermove", (event) => {
  if (!drawerDragging) return;
  dragDistance = Math.max(0, event.clientY - dragStartY);
  drawer.style.transform = `translateY(${dragDistance}px)`;
});
function endDrawerDrag() {
  if (!drawerDragging) return;
  drawerDragging = false;
  drawer.classList.remove("dragging");
  drawer.style.transform = "";
  if (dragDistance > 90) setDrawer(false, false);
  dragDistance = 0;
}
drawerHead.addEventListener("pointerup", endDrawerDrag);
drawerHead.addEventListener("pointercancel", endDrawerDrag);

$("email-change-form").addEventListener("submit", (e) => {
  e.preventDefault();
  requestEmailChange();
});
$("email-confirm-form").addEventListener("submit", (e) => {
  e.preventDefault();
  confirmEmailChange();
});
$("email-cancel").addEventListener("click", cancelEmailChange);
$("account-username-form").addEventListener("submit", (e) => {
  e.preventDefault();
  saveUsername();
});
$("account-username-input").addEventListener("input", () => {
  accountUsernameDirty = true;
});
$("account-name-form").addEventListener("submit", (e) => {
  e.preventDefault();
  saveDisplayName();
});
$("account-name").addEventListener("input", () => {
  accountNameDirty = true;
});
$("account-copy-username").addEventListener("click", async () => {
  const handle = state.user?.username;
  if (!handle) return;
  try {
    await navigator.clipboard.writeText(`@${handle}`);
    setStatus("Username copied.");
  } catch (_) {
    setStatus(`@${handle}`);
  }
});
$("password-form").addEventListener("submit", (e) => {
  e.preventDefault();
  changePassword();
});
mfaPasswordInput();
$("mfa-enroll").addEventListener("click", startMfaSetup);
$("mfa-cancel").addEventListener("click", () => renderMfa(false));
$("mfa-copy-secret").addEventListener("click", async () => {
  try {
    await navigator.clipboard.writeText($("mfa-secret").textContent);
    setStatus("Key copied.");
  } catch (_) {
    setStatus("Copy the key by hand.");
  }
});
$("mfa-verify-form").addEventListener("submit", verifyMfaSetup);
$("mfa-disable-form").addEventListener("submit", disableMfa);
$("delete-account").addEventListener("click", deleteAccount);
$("crash-send").addEventListener("click", sendCrash);
$("crash-dismiss").addEventListener("click", () => {
  show($("crash-banner"), false);
  lastCrash = null;
});

$("offline-map-download")?.addEventListener("click", downloadOfflineMap);
$("offline-map-remove")?.addEventListener("click", removeOfflineMap);
$("empty-download")?.addEventListener("click", downloadOfflineMap);
$("empty-online")?.addEventListener("click", () => {
  const toggle = $("online-map-toggle");
  if (toggle && !toggle.checked) {
    toggle.checked = true;
    toggle.dispatchEvent(new Event("change", { bubbles: true }));
  }
  updateMapEmptyState();
});
$("online-map-toggle")?.addEventListener("change", updateMapEmptyState);
$("empty-dismiss")?.addEventListener("click", () => {
  try {
    sessionStorage.setItem(EMPTY_MAP_DISMISSED_KEY, "1");
  } catch {
    // Storage blocked: the prompt simply hides for this view only.
  }
  $("map-empty-state")?.classList.add("hidden");
});
$("drawer-close")?.addEventListener("click", () => setDrawer(false));

function setTrail(visible) {
  state.trailVisible = visible;
  const box = $("layer-trail");
  if (box) box.checked = visible;
  renderToday();
  updateMap();
  if (visible && state.history.length >= 2) {
    ensureMap()
      .then((map) =>
        map.fitRoute({
          points: state.history.map((point) => [point.latitude, point.longitude]),
        }),
      )
      .catch(() => {});
  }
}

$("trail-toggle")?.addEventListener("click", () => setTrail(!state.trailVisible));
$("layer-trail")?.addEventListener("change", (event) => setTrail(event.target.checked));

// ---------------------------------------------------------------------------
// Map options: basemap and layers
// ---------------------------------------------------------------------------
/**
 * The account card's checkbox decides online vs offline; satellite is the
 * online style with EOX imagery underneath (map-layers.js).
 */
function currentBasemap() {
  if (!$("online-map-toggle")?.checked) return "offline";
  return mapApi?.getLayers?.().satellite ? "satellite" : "streets";
}

function renderBasemap() {
  const active = currentBasemap();
  for (const kind of ["offline", "streets", "satellite"]) {
    const button = $(`basemap-${kind}`);
    if (!button) continue;
    button.classList.toggle("active", kind === active);
    button.setAttribute("aria-pressed", String(kind === active));
  }
  const layers = mapApi?.getLayers?.() || {};
  const buildings = $("layer-buildings");
  if (buildings) buildings.checked = Boolean(layers.buildings);
  const terrain = $("layer-terrain");
  if (terrain) terrain.checked = Boolean(layers.terrain);
}

function chooseBasemap(kind) {
  const toggle = $("online-map-toggle");
  if (!toggle) return;
  const online = kind !== "offline";
  mapApi?.setLayers({ satellite: kind === "satellite" });
  if (toggle.checked !== online) {
    toggle.checked = online;
    // The map module switches the style on this event.
    toggle.dispatchEvent(new Event("change", { bubbles: true }));
  }
  renderBasemap();
}

function setMapControls(open) {
  const panel = $("map-controls");
  const button = $("map-layers-toggle");
  if (!panel || !button) return;
  if (open) renderBasemap();
  panel.classList.toggle("hidden", !open);
  button.setAttribute("aria-expanded", String(open));
}

$("map-layers-toggle")?.addEventListener("click", () => {
  setMapControls($("map-controls").classList.contains("hidden"));
});
$("basemap-offline")?.addEventListener("click", () => chooseBasemap("offline"));
$("basemap-streets")?.addEventListener("click", () => chooseBasemap("streets"));
$("basemap-satellite")?.addEventListener("click", () => chooseBasemap("satellite"));
$("online-map-toggle")?.addEventListener("change", (event) => {
  // Imagery needs the online style; turning the online map off drops it too.
  if (!event.target.checked && mapApi?.getLayers?.().satellite) {
    mapApi.setLayers({ satellite: false });
  }
  renderBasemap();
});
$("layer-buildings")?.addEventListener("change", (event) => {
  mapApi?.setLayers({ buildings: event.target.checked });
});
$("layer-terrain")?.addEventListener("change", (event) => {
  mapApi?.setLayers({ terrain: event.target.checked });
});
$("layer-friends")?.addEventListener("change", (event) => {
  state.layers.friends = event.target.checked;
  updateMap();
});
$("layer-notes")?.addEventListener("change", (event) => {
  state.layers.notes = event.target.checked;
  updateMap();
});
document.addEventListener("keydown", (event) => {
  if (event.key === "Escape") setMapControls(false);
});
document.addEventListener("click", (event) => {
  const panel = $("map-controls");
  const button = $("map-layers-toggle");
  if (!panel || panel.classList.contains("hidden")) return;
  if (panel.contains(event.target) || button?.contains(event.target)) return;
  setMapControls(false);
});

// The theme toggle must repaint the map too, not only the page chrome.
document.addEventListener("pinpoint:theme", (event) => {
  mapApi?.setTheme(event.detail === "dark" ? "dark" : "light");
});

// ---------------------------------------------------------------------------
// OAuth sign-in
// ---------------------------------------------------------------------------
const OAUTH_NAMES = { google: "Google", github: "GitHub" };
const OAUTH_ERRORS = {
  provider_denied: "The provider sign-in was cancelled.",
  state_mismatch: "The sign-in attempt expired. Try again.",
  exchange_failed: "The provider sign-in failed. Try again.",
  userinfo_failed: "The provider did not return your profile. Try again.",
  email_missing: "The provider did not share an email address.",
  email_unverified: "The provider email is not verified.",
  email_exists:
    "An account with this email already exists. Sign in with your password first; linking a provider is not automatic.",
  account_disabled: "This account is disabled.",
  account_failed: "The account could not be created. Try again.",
  provider_unknown: "This sign-in provider is not enabled.",
};

async function loadOauthProviders() {
  const box = $("oauth-buttons");
  if (!box) return;
  try {
    const data = await api("/api/v1/auth/providers");
    const providers = Array.isArray(data?.providers) ? data.providers : [];
    box.innerHTML = "";
    for (const provider of providers) {
      const button = document.createElement("button");
      button.type = "button";
      button.className = "secondary";
      button.textContent = `Continue with ${OAUTH_NAMES[provider] || provider}`;
      button.addEventListener("click", () => {
        window.location.assign(
          `/api/v1/auth/oauth/${encodeURIComponent(provider)}/start`,
        );
      });
      box.appendChild(button);
    }
    show(box, providers.length > 0);
  } catch (_) {
    show(box, false);
  }
}

function showOauthError() {
  const params = new URLSearchParams(window.location.search);
  const code = params.get("oauth_error");
  if (!code) return;
  setStatus(OAUTH_ERRORS[code] || "Provider sign-in failed.", true);
  params.delete("oauth_error");
  const rest = params.toString();
  history.replaceState(null, "", `${location.pathname}${rest ? `?${rest}` : ""}`);
}

loadOauthProviders();
showOauthError();

$("note-photo")?.addEventListener("change", async (event) => {
  const file = event.target.files?.[0];
  const preview = $("note-preview");
  notePhotoData = null;
  show(preview, false);
  preview.removeAttribute("src");
  if (!file) return;
  try {
    notePhotoData = await readNotePhoto(file);
    preview.src = notePhotoData;
    show(preview, true);
  } catch (error) {
    event.target.value = "";
    setStatus(error.message, true);
  }
});

$("note-form")?.addEventListener("submit", async (event) => {
  event.preventDefault();
  const message = $("note-message").value.trim();
  if (!message) {
    setStatus("Write a message for the note.", true);
    return;
  }
  try {
    const map = await ensureMap();
    const center = map.map.getCenter();
    const latitude = pendingNotePoint?.lat ?? center.lat;
    const longitude = pendingNotePoint?.lon ?? center.lng;
    const note = await api("/api/v1/locations/notes", {
      method: "POST",
      body: {
        latitude,
        longitude,
        label: $("note-label").value.trim(),
        message,
        ...(notePhotoData ? { photo: notePhotoData } : {}),
      },
    });
    $("note-form").reset();
    notePhotoData = null;
    pendingNotePoint = null;
    show($("note-preview"), false);
    $("note-preview").removeAttribute("src");
    setStatus("Private note saved.");
    await refresh();
    showNote(note);
  } catch (error) {
    setStatus(error.message, true);
  }
});

refreshOfflineBanner();
registerOfflineWorker().then(() => refreshOfflineBanner());

// Initial session check (cookie may already be valid).
initAppearance();

(async () => {
  try {
    const me = await api("/api/v1/auth/me");
    state.user = me;
    await enterApp();
  } catch (_) {
    show($("login-panel"), true);
    show($("app-panel"), false);
    show($("session-bar"), false);
  }
})();

// Account → Server. The web app talks only to the server that served it, so
// using another server means opening the app there and signing in; sessions
// and message keys never cross servers (server-address.js).
const RECENT_SERVERS_KEY = "pinpoint.recentServers";
function loadRecentServers() {
  try {
    const list = JSON.parse(localStorage.getItem(RECENT_SERVERS_KEY) || "[]");
    return Array.isArray(list) ? list : [];
  } catch {
    return [];
  }
}
function openServer(origin) {
  const host = new URL(origin).host;
  if (!window.confirm(`Open Pinpoint on ${host}? You'll sign in there; you stay signed in here.`)) return;
  try {
    localStorage.setItem(RECENT_SERVERS_KEY, JSON.stringify(rememberServer(loadRecentServers(), origin)));
  } catch {
    // Storage can be unavailable; switching still works.
  }
  window.location.assign(`${origin}/`);
}
function renderServerCard() {
  const current = $("server-current");
  if (current) current.textContent = window.location.host;
  const list = $("server-recent");
  if (!list) return;
  list.innerHTML = "";
  for (const origin of loadRecentServers().filter((o) => o !== window.location.origin)) {
    const li = document.createElement("li");
    const name = document.createElement("span");
    name.textContent = new URL(origin).host;
    const open = document.createElement("button");
    open.type = "button";
    open.className = "secondary";
    open.textContent = "Open";
    open.addEventListener("click", () => openServer(origin));
    li.append(name, open);
    list.appendChild(li);
  }
}
$("server-form")?.addEventListener("submit", (event) => {
  event.preventDefault();
  const error = $("server-error");
  const result = normalizeServerUrl($("server-url").value, window.location.origin);
  const message = !result.ok
    ? result.error
    : result.same
      ? "That's the server you're using now."
      : "";
  error.textContent = message;
  show(error, Boolean(message));
  if (message) return;
  openServer(result.origin);
});
renderServerCard();
