# Phase 1: API Key Configuration + History Gallery

## Overview

Add persistent configuration (API Key, Base URL, Model) and a local image gallery with auto-save, enabling users to customize their API endpoint and browse/reuse past generations.

## Data Model

### Config — `AppData/com.gptimage2.app/config.json`

```json
{
  "api_key": "sk-xxx",
  "base_url": "https://api.openai.com/v1",
  "model": "gpt-image-2",
  "gallery_dir": "D:/MyImages/GPT"
}
```

### Gallery Index — `{gallery_dir}/.gpt-image-index.json`

```json
{
  "items": [
    {
      "id": "20260527_143022_a1b2",
      "filename": "20260527_143022_a1b2.png",
      "prompt": "一只橘猫趴在书桌上",
      "revised_prompt": "...",
      "mode": "generate",
      "params": { "ratio": 0, "quality": "auto", "format": "png", "moderation": "auto" },
      "created_at": "2026-05-27T14:30:22Z"
    }
  ]
}
```

File naming: `{YYYYMMDD}_{HHmmss}_{4-char-hex}.{format}`

## Backend (Tauri Commands)

### New Commands

| Command | Params | Returns | Purpose |
|---------|--------|---------|---------|
| `get_config` | — | `Config` | Read config on startup |
| `save_config` | `api_key, base_url, model` | `()` | Persist config |
| `has_config` | — | `bool` | Check if API key is configured |
| `get_history` | — | `Vec<HistoryItem>` | Read gallery index |
| `delete_history_item` | `id` | `()` | Delete index entry + image file |
| `set_gallery_dir` | `path` | `()` | Set gallery directory in config |

### Modified Commands

- `generate_image` / `edit_image`: Read key/url/model from config (remove hardcoded values). On success, auto-save image to gallery_dir and append to index. Skip save if gallery_dir is unset.

### Error Handling

- No API key configured → return "请先配置 API Key"
- gallery_dir missing or no write permission → warn but don't block generation
- Index file corrupt → recreate from directory scan

## Frontend UI

### First-Launch Setup

- On mount, call `has_config`. If false → render full-screen setup overlay.
- Three fields: API Key (required), Base URL (prefilled default), Model (prefilled default).
- "开始使用" button calls `save_config`, then loads main UI.

### Settings Access (Gear Icon)

- Location: sidebar header, right of "GPT Image 2" title.
- Opens modal dialog with same fields as setup + gallery_dir selector.
- Gallery dir field shows current path + "选择目录" button (Tauri directory dialog).

### Gallery Tab

- Tabs become: `[生成, 编辑, 图库]`
- Sidebar content when gallery tab active: search input (filter by prompt) + sort toggle.
- Right preview area: grid of thumbnail images from history.
- If gallery_dir unset: show onboarding prompt with directory picker button.

### Image Detail View

- Click thumbnail → right area switches to detail view:
  - Full-size image
  - Metadata: prompt, revised_prompt, ratio, quality, format, timestamp
  - Actions: "重新使用参数" (fills params into generate/edit tab and switches), "删除" (confirm dialog then delete)
  - "返回图库" button

## Constraints

- No cloud sync, no multi-device sharing
- No tagging/categorization (deferred to Phase 3)
- No pagination — load full index, lazy-load thumbnail images
- No config encryption — desktop app, OS-level file permissions suffice
- Thumbnails: use original images with CSS sizing, no separate thumbnail generation
- Directory change: old directory's files stay untouched, new directory starts fresh

## Capabilities Changes

Add to `src-tauri/capabilities/default.json`:
- `fs:allow-read-file` with `{ "path": "**" }`
- `fs:allow-read-dir` with `{ "path": "**" }`

## Verification

1. Fresh launch → setup screen appears, can configure and save
2. Gear icon → modal opens with saved values, can edit
3. Generate image → auto-saved to gallery_dir, appears in gallery tab
4. Gallery tab → grid shows thumbnails, click opens detail
5. Detail view → "重新使用参数" fills correct tab, "删除" removes file + index entry
6. No gallery_dir set → generation still works, manual download still works
