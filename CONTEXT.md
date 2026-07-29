# Context

GPT-Image-2 — Tauri 2 desktop app (React 19 + TS frontend, Rust backend) wrapping an
OpenAI-compatible image-generation API. UI language is Chinese (zh-CN).

## Glossary

### Theme

- **Theme preference** (主题设置): the value the user picks in Settings — one of
  `light`, `dark`, or `auto`. This is what is persisted and what the user controls.
  It says *how the theme should be decided*, not what the result is.

- **Resolved theme** (生效主题): the concrete `light` or `dark` value actually
  applied to the DOM. When the preference is `auto`, the resolved theme is computed
  from the OS via `prefers-color-scheme`. This is the only thing the visual layer
  (CSS variables) ever cares about.

- **Theme preference ≠ resolved theme**: a user with preference `auto` on a dark OS
  has resolved theme `dark`. The two must never be conflated.

### Config (pre-existing, for reference)

- **AppConfig**: backend-persisted settings (`api_key`, `base_url`, `model`,
  `gallery_dir`) stored in `config.json` via Rust Tauri commands. Theme preference
  is *not* part of AppConfig — it is a separate, frontend-persisted concern.
