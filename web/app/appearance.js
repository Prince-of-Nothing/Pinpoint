// Map appearance: label size + icon size, persisted on this device.
// Mirrors Magic Earth's "Map Appearance" setting without touching the data.

const $ = (id) => document.getElementById(id);
const KEY = "pinpoint.mapAppearance.v1";
const THEME_KEY = "pinpoint.theme.v1";
const DEFAULTS = { label: 12, icon: 26 };

// Themes: id, label, and whether the page is dark (the map and a few icons
// follow the kind, not the id). Colours live in tokens.css.
export const THEMES = [
  { id: "light", label: "Limestone", dark: false },
  { id: "dark", label: "Forest night", dark: true },
  { id: "midnight", label: "Midnight", dark: true },
  { id: "sand", label: "Sand", dark: false },
  { id: "ocean", label: "Ocean", dark: false },
  { id: "contrast", label: "High contrast", dark: true },
];
// Fonts use what the device already has; nothing is downloaded.
export const FONTS = [
  { id: "system", label: "System", stack: 'system-ui, -apple-system, "Segoe UI", sans-serif' },
  { id: "sans", label: "Clean sans", stack: '"Noto Sans", "Helvetica Neue", Arial, sans-serif' },
  { id: "serif", label: "Serif", stack: '"Noto Serif", Georgia, "Times New Roman", serif' },
  {
    id: "readable",
    label: "Easy to read",
    stack: '"Atkinson Hyperlegible", Verdana, "DejaVu Sans", Tahoma, sans-serif',
  },
  { id: "mono", label: "Fixed width", stack: 'ui-monospace, "Cascadia Mono", Menlo, "DejaVu Sans Mono", monospace' },
];
export const TEXT_SIZES = [
  { id: 90, label: "Small" },
  { id: 100, label: "Normal" },
  { id: 115, label: "Large" },
  { id: 130, label: "Extra large" },
];
const FONT_KEY = "pinpoint.font.v1";
const TEXT_KEY = "pinpoint.textsize.v1";

function stored(key) {
  try {
    return localStorage.getItem(key);
  } catch (_) {
    return null; // storage blocked: the defaults are safe
  }
}
function remember(key, value) {
  try {
    localStorage.setItem(key, String(value));
  } catch (_) {
    // keep the session usable when storage is blocked
  }
}
export function themeById(id) {
  return THEMES.find((t) => t.id === id) || THEMES[0];
}
export function fontById(id) {
  return FONTS.find((f) => f.id === id) || FONTS[0];
}
export function textSizeById(id) {
  return TEXT_SIZES.find((t) => String(t.id) === String(id)) || TEXT_SIZES[1];
}

function fillSelect(select, items, current) {
  if (!select) return;
  select.replaceChildren(
    ...items.map((item) => {
      const option = document.createElement("option");
      option.value = String(item.id);
      option.textContent = item.label;
      option.selected = String(item.id) === String(current);
      return option;
    }),
  );
}

function initTheme() {
  const root = document.documentElement;
  const themeSelect = $("theme-select");
  const fontSelect = $("font-select");
  const sizeSelect = $("textsize-select");
  let theme = themeById(stored(THEME_KEY));
  let font = fontById(stored(FONT_KEY));
  let size = textSizeById(stored(TEXT_KEY));
  const render = () => {
    root.dataset.theme = theme.id;
    root.dataset.themeKind = theme.dark ? "dark" : "light";
    root.style.setProperty("--font-body", font.stack);
    root.style.setProperty("--text-scale", String(size.id / 100));
    // The map only knows light and dark.
    document.dispatchEvent(
      new CustomEvent("pinpoint:theme", { detail: theme.dark ? "dark" : "light" }),
    );
  };
  fillSelect(themeSelect, THEMES, theme.id);
  fillSelect(fontSelect, FONTS, font.id);
  fillSelect(sizeSelect, TEXT_SIZES, size.id);
  render();
  themeSelect?.addEventListener("change", () => {
    theme = themeById(themeSelect.value);
    remember(THEME_KEY, theme.id);
    render();
  });
  fontSelect?.addEventListener("change", () => {
    font = fontById(fontSelect.value);
    remember(FONT_KEY, font.id);
    render();
  });
  sizeSelect?.addEventListener("change", () => {
    size = textSizeById(sizeSelect.value);
    remember(TEXT_KEY, size.id);
    render();
  });
}

function load() {
  try {
    const raw = JSON.parse(localStorage.getItem(KEY) || "{}");
    return {
      label: clamp(Number(raw.label) || DEFAULTS.label, 10, 18),
      icon: clamp(Number(raw.icon) || DEFAULTS.icon, 18, 40),
    };
  } catch (_) {
    return { ...DEFAULTS };
  }
}

function clamp(value, min, max) {
  return Math.max(min, Math.min(max, value));
}

function apply(settings) {
  const root = document.documentElement;
  root.style.setProperty("--map-label-size", `${settings.label}px`);
  root.style.setProperty("--map-pin-size", `${settings.icon}px`);
  const labelInput = $("map-label-size");
  const iconInput = $("map-icon-size");
  if (labelInput) labelInput.value = String(settings.label);
  if (iconInput) iconInput.value = String(settings.icon);
  const labelValue = $("map-label-value");
  const iconValue = $("map-icon-value");
  if (labelValue) labelValue.textContent = `${settings.label}px`;
  if (iconValue) iconValue.textContent = `${settings.icon}px`;
}

function save(settings) {
  try {
    localStorage.setItem(KEY, JSON.stringify(settings));
  } catch (_) {
    // private mode/quota: keep the current session usable
  }
}

export function initAppearance() {
  initTheme();
  let settings = load();
  apply(settings);

  $("map-label-size").addEventListener("input", (e) => {
    settings = { ...settings, label: clamp(Number(e.target.value), 10, 18) };
    apply(settings);
    save(settings);
  });
  $("map-icon-size").addEventListener("input", (e) => {
    settings = { ...settings, icon: clamp(Number(e.target.value), 18, 40) };
    apply(settings);
    save(settings);
  });
  $("map-appearance-reset").addEventListener("click", () => {
    settings = { ...DEFAULTS };
    apply(settings);
    save(settings);
  });
}
