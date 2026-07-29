/**
 * Theme preference + resolution logic.
 *
 * See docs/adr/0001-theme-switching.md for the architecture.
 *
 * Two distinct concepts (see CONTEXT.md):
 *  - ThemePreference: what the user picked in Settings (`light`/`dark`/`auto`).
 *  - ResolvedTheme:   the concrete `light`/`dark` applied to the DOM. When the
 *                     preference is `auto`, this is computed from the OS.
 */

const STORAGE_KEY = "theme-preference";
const ACCENT_STORAGE_KEY = "accent-preference";

export type ThemePreference = "light" | "dark" | "auto";
export type ResolvedTheme = "light" | "dark";
export type AccentPreference = "teal" | "blue" | "violet" | "rose";

const VALID_PREFERENCES: ThemePreference[] = ["light", "dark", "auto"];
const VALID_ACCENTS: AccentPreference[] = ["teal", "blue", "violet", "rose"];

/** Read the persisted preference; defaults to `auto`. */
export function getPreference(): ThemePreference {
  const raw = localStorage.getItem(STORAGE_KEY);
  return VALID_PREFERENCES.includes(raw as ThemePreference)
    ? (raw as ThemePreference)
    : "auto";
}

/** Persist the user's choice. */
export function setPreference(pref: ThemePreference): void {
  localStorage.setItem(STORAGE_KEY, pref);
}

/** Read the persisted accent; defaults to the original teal palette. */
export function getAccentPreference(): AccentPreference {
  const raw = localStorage.getItem(ACCENT_STORAGE_KEY);
  return VALID_ACCENTS.includes(raw as AccentPreference)
    ? (raw as AccentPreference)
    : "teal";
}

function applyAccent(accent: AccentPreference): void {
  document.documentElement.dataset.accent = accent;
}

/** Resolve the OS theme via the system media query. */
function systemTheme(): ResolvedTheme {
  return window.matchMedia("(prefers-color-scheme: dark)").matches
    ? "dark"
    : "light";
}

/**
 * Compute the concrete theme that should be applied, given a preference.
 * `auto` defers to the OS.
 */
export function resolveTheme(pref: ThemePreference): ResolvedTheme {
  return pref === "auto" ? systemTheme() : pref;
}

/** Apply a resolved theme to <html data-theme="...">. */
function applyTheme(theme: ResolvedTheme): void {
  document.documentElement.dataset.theme = theme;
}

/**
 * Initialize the theme synchronously before React renders.
 * Applies the resolved theme immediately, then — when the preference is `auto` —
 * keeps it in sync as the OS theme changes.
 *
 * Returns the resolved theme so the caller (main.tsx) can know the first paint's
 * theme. Call this exactly once, before `createRoot().render()`.
 */
export function initTheme(): ResolvedTheme {
  const pref = getPreference();
  const resolved = resolveTheme(pref);
  applyAccent(getAccentPreference());
  applyTheme(resolved);

  if (pref === "auto") {
    watchSystemTheme((sys) => {
      // Only react while still in auto mode (a manual pick re-inits this).
      if (getPreference() === "auto") applyTheme(sys);
    });
  }

  return resolved;
}

/**
 * React to OS theme changes while the preference is `auto`. Idempotent:
 * registering multiple times only keeps one active listener.
 */
let systemListener: ((e: MediaQueryListEvent) => void) | null = null;
function watchSystemTheme(cb: (theme: ResolvedTheme) => void): void {
  const mql = window.matchMedia("(prefers-color-scheme: dark)");
  if (systemListener) mql.removeEventListener("change", systemListener);
  systemListener = () => cb(systemTheme());
  mql.addEventListener("change", systemListener);
}

/**
 * Update the preference from the UI. Persists it, applies the new resolved
 * theme immediately, and re-arms the system listener so `auto` keeps tracking
 * the OS. Use this from Settings.tsx.
 */
export function changePreference(pref: ThemePreference): ResolvedTheme {
  setPreference(pref);
  return initTheme();
}

/** Persist and apply a user-selected accent immediately. */
export function changeAccentPreference(accent: AccentPreference): void {
  localStorage.setItem(ACCENT_STORAGE_KEY, accent);
  applyAccent(accent);
}
