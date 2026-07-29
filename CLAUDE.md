# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Build & Development Commands

```bash
# Install dependencies (uses pnpm)
pnpm install

# Development — launches Vite dev server + Tauri window together
pnpm tauri dev

# Build production bundle (frontend + native binary)
pnpm tauri build

# Frontend only (no Tauri shell)
pnpm dev        # Vite dev server at localhost:5173
pnpm build      # TypeScript check + Vite production build
```

## Architecture

Tauri 2 desktop app wrapping a GPT-Image-2 API client. Two layers:

**Frontend** (`src/`): Single-file React app (`App.tsx`) using Vite. No router, no state library — all state lives in `App` component via `useState`. Communicates with the backend through `@tauri-apps/api/core` `invoke()`. Uses Tauri plugins for native file dialogs and filesystem writes.

**Backend** (`src-tauri/src/lib.rs`): Rust. Exposes two Tauri commands:
- `generate_image` — text-to-image via JSON POST to `/images/generations`
- `edit_image` — image editing via multipart POST to `/images/edits` (accepts 1-4 base64 reference images)

Both commands hit an OpenAI-compatible API, return base64-encoded image data + optional revised prompt. Error classification maps HTTP status codes and response bodies to user-facing Chinese error messages.

**Tauri capabilities** (`src-tauri/capabilities/default.json`): grants dialog and filesystem write permissions (unrestricted path).

## Key Conventions

- UI language is Chinese (zh-CN) — all user-facing strings, error messages, and log entries are in Chinese.
- The Rust backend uses `reqwest` with 300s timeouts for image generation (these calls are slow).
- Image data flows as base64 strings between frontend and backend (no temp files).
- The `ratio` parameter is an integer index (0-5) mapped to size strings in `ratio_to_size()`.

## Agent skills

### Issue tracker

Issues live as GitHub issues in this repo (via the `gh` CLI). See `docs/agents/issue-tracker.md`.

### Triage labels

Uses the five canonical triage labels as-is (needs-triage, needs-info, ready-for-agent, ready-for-human, wontfix). See `docs/agents/triage-labels.md`.

### Domain docs

Single-context layout: one `CONTEXT.md` + `docs/adr/` at the repo root. See `docs/agents/domain.md`.
