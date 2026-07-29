# ADR 0001: Theme switching mechanism and persistence

- **Status:** Accepted
- **Date:** 2026-07-29

## Context

The app ships with a single dark palette defined in `src/style.css` under `:root`.
We want an **automatic light/dark switch** that follows the OS by default while
still letting the user override it.

This interacts with two existing decisions:

- All other settings (`api_key`, `base_url`, `model`, `gallery_dir`) are persisted
  in the backend `config.json` via Rust Tauri commands, read **asynchronously**
  through `invoke`.
- There is no `localStorage` usage anywhere in the frontend today.

The API-key storage statement above was later superseded by ADR 0010; the theme
decision remains unchanged.

## Decision

1. **Persist the theme preference in frontend `localStorage`**, *not* in the
   backend `config.json` with the rest of AppConfig.

2. **Apply the theme via a `data-theme` attribute** on `<html>`. `:root` carries
   the light palette as the default; `:root[data-theme="dark"]` overrides it.

3. **Resolve the theme synchronously, before React renders**, in `main.tsx`.

4. **The user-facing setting is a three-way preference** — `light` / `dark` /
   `auto`. When it is `auto`, the resolved theme is computed from
   `prefers-color-scheme`, and a live `matchMedia` listener keeps it in sync as
   the OS theme changes. The default for a fresh user is `auto`.

5. The choice lives in the existing **Settings modal** (`Settings.tsx`), as a
   radio group alongside the other settings.

## Rationale / alternatives considered

**Why localStorage over backend config.json?**
The resolved theme must be applied *before first paint* to avoid a flash of the
wrong theme. `localStorage.getItem` is synchronous and runs in `main.tsx` before
`createRoot().render()`. The backend path is read via `await invoke("get_config")`,
which resolves on a later tick — producing a visible dark flash for light-OS
users. Theme is a purely presentational concern with no backend involvement, so
keeping it out of AppConfig also preserves a clean separation.

**Why `data-theme` over a `.dark` class?**
Both work. `data-theme` carries its value semantically (`light`/`dark`) and reads
more clearly in CSS selectors than a bare class. The project does not use
Tailwind, so the Tailwind-class convention buys us nothing.

**Why a live `matchMedia` listener (not just read-once-at-startup)?**
A read-once approach would stop following the OS after launch, which undercuts the
word "automatic". The listener fully delivers on the feature.

## Consequences

- Theme preference is stored separately from AppConfig — there are now two
  persistence locations. This is acceptable because they belong to different
  layers (presentation vs. backend config).
- `main.tsx` gains a small synchronous initialization step; it must stay before
  `render()`.
- A new `src/theme.ts` centralizes preference read/write + resolution so
  `main.tsx` and `Settings.tsx` share one source of truth.
- The dark-only decorative CSS (shadows, noise overlay opacity, radial-gradient
  backdrop, `rgba(0,0,0,…)` scrims) must be tuned per theme rather than left as
  hardcoded dark values.
