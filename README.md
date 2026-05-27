# GPT Image 2

[中文](#中文) | [English](#english)

---

## 中文

基于 Tauri 2 的 GPT-Image-2 桌面客户端，支持文生图、图片编辑和图库管理。

### 功能

- **文生图** — 输入提示词，选择比例/质量/格式，一键生成图片
- **图片编辑** — 上传 1-4 张参考图，描述修改效果
- **图库管理** — 瀑布流浏览、搜索筛选、收藏、批量操作、灯箱详情
- **本地存储** — 生成的图片自动保存到本地，附带完整元数据

### 技术栈

- **前端**: React + TypeScript + Vite
- **后端**: Rust (Tauri 2)
- **API**: OpenAI GPT-Image-2 (兼容接口)

### 开发

```bash
# 安装依赖
pnpm install

# 启动开发环境（Vite + Tauri）
pnpm tauri dev

# 构建生产版本
pnpm tauri build
```

### 系统要求

- Node.js 18+
- pnpm
- Rust toolchain (rustup)
- Windows 10/11（目前仅测试 Windows）

---

## English

A Tauri 2 desktop client for GPT-Image-2, supporting text-to-image generation,
image editing, and gallery management.

### Features

- **Text-to-Image** — Enter a prompt, pick aspect ratio/quality/format, generate
- **Image Editing** — Upload 1-4 reference images, describe the desired edit
- **Gallery** — Masonry grid, search/filter, favorites, batch operations, lightbox
- **Local Storage** — Generated images auto-saved locally with full metadata

### Tech Stack

- **Frontend**: React + TypeScript + Vite
- **Backend**: Rust (Tauri 2)
- **API**: OpenAI GPT-Image-2 (compatible endpoints)

### Development

```bash
# Install dependencies
pnpm install

# Start dev environment (Vite + Tauri)
pnpm tauri dev

# Production build
pnpm tauri build
```

### Requirements

- Node.js 18+
- pnpm
- Rust toolchain (rustup)
- Windows 10/11 (only tested on Windows so far)

---

## License

MIT
