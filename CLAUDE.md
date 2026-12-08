# CanvasBridge Repository Guide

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

Independent Tauri 2 desktop workbench for OpenAI-compatible, Gemini, and xAI
image APIs. Two layers:

**Frontend** (`src/`): React 19 + TypeScript using Vite. `App.tsx` owns the creation workflows and coordinates settings, gallery, filters, result cards, and lightbox views. It communicates with the backend through Tauri `invoke()` calls and events.

**Backend** (`src-tauri/src/`): Rust modules own configuration and OS-vault credentials, validated local inputs, request routing, retries/fallback, cancellation, guarded downloads, persisted job history, and gallery operations. `lib.rs` exposes those operations as Tauri commands.

The active configuration selects one protocol, API address, and default model. The legacy `image2` channel identifier remains in storage and IPC. Native xAI uses the active protocol configuration.

**Tauri capabilities** (`src-tauri/capabilities/default.json`): grants the native dialog and filesystem permissions required by the workflows.

## Key Conventions

- UI language is Chinese (zh-CN) — all user-facing strings, error messages, and log entries are in Chinese.
- The Rust backend validates, downloads, and writes image data; the frontend receives saved-result metadata rather than owning remote downloads.
- Real API calls can be slow and billable. Tests must not send generation requests.
- Product naming and public copy must remain provider-independent. The request and image-processing logic may be described as informed by `micu-image-mcp`, but never as an official MicuAPI project or source-code derivative.

## Agent skills

### Issue tracker

Issues live as GitHub issues in this repo (via the `gh` CLI). See `docs/agents/issue-tracker.md`.

### Triage labels

Uses the five canonical triage labels as-is (needs-triage, needs-info, ready-for-agent, ready-for-human, wontfix). See `docs/agents/triage-labels.md`.

### Domain docs

Single-context layout: one `CONTEXT.md` + `docs/adr/` at the repo root. See `docs/agents/domain.md`.
