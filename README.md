# CanvasBridge

[中文](#中文) | [English](#english)

<img src="assets/canvasbridge-icon.png" alt="CanvasBridge 图标" width="128" />

## 中文

CanvasBridge 是一款面向非技术创作者的独立 AIGC 桌面工作台。它把 GPT-Image-2 的生成、编辑、批处理和图库管理整理成完整的图形化流程，并可连接支持 OpenAI 图像接口的中转服务，无需运行 Python、MCP Server 或编写 API 调用代码。

### 能力

- 文生图：支持 1K、2K、4K 请求，按尺寸自动选择 `gpt-image-2` 或 `gpt-image-2-pro`。
- 单图编辑：支持图片指令编辑以及同尺寸 alpha PNG 蒙版。
- 批量编辑：最多处理 20 张输入图；普通模型并发执行，Pro 模型串行执行。
- 多图参考：将 2-10 张参考图融合为一张新结果。
- 任务控制：支持取消、自动重试、明确降级、部分成功以及失败项重试。
- 图库管理：支持搜索、模式与比例筛选、收藏、批量导出、删除、灯箱查看和基于结果继续编辑。
- 本地交付：后端直接校验并保存文件，记录请求尺寸、实际尺寸、模型、格式和任务历史。

### 配置与安全

- 默认 Base URL 为 `https://www.micuapi.ai`，可在设置中替换为兼容服务地址。
- API Key 保存在操作系统凭据库，不写入 JSON 配置。
- 支持直连或系统/环境代理、URL 优先或 base64 响应策略。
- 本地输入仅接受 PNG/JPEG/WebP；远端下载包含 SSRF 地址检查、重定向禁用和 25MB 响应上限。
- 新安装默认将结果保存到系统图片目录下的 `CanvasBridge` 文件夹。

首次启动需要配置可用的 Image2 API Key。保存新凭据或更改 Base URL 时，应用会通过 `/v1/models` 检查服务与模型可用性；网络故障时可以明确选择保存为未验证配置。

### 独立性说明

CanvasBridge 是独立第三方项目，与 MicuAPI 不存在隶属、合作、代表或背书关系，项目作者仅是相关服务的普通用户。

本项目的请求路由、尺寸处理、重试降级和结果保存策略借鉴了 [Micu Image MCP 文档](https://docs.micuapi.ai/tools#micu-image-mcp) 与 [Subaru486desuwa/micu-image-mcp](https://github.com/Subaru486desuwa/micu-image-mcp) 展示的处理逻辑。实现采用本项目自己的 Rust/Tauri 架构，不会嵌入或启动其 Python/MCP 运行时。

### 开发

```bash
pnpm install
pnpm tauri dev
pnpm tauri build
```

要求 Node.js 18+、pnpm、Rust 工具链和 Tauri 2 的平台构建依赖。真实生成请求可能计费；仓库测试不会调用图像 API。

## English

CanvasBridge is an independent desktop AIGC workbench for nontechnical creators. It turns GPT-Image-2 generation, editing, batch workflows, and gallery management into a complete graphical workflow and connects to relay services that expose OpenAI-compatible image APIs.

It supports text-to-image generation, single-image editing with optional masks, batch editing, multi-reference generation, automatic model and size routing, cancellation, retries and explicit fallback metadata, partial results, guarded downloads, local file conversion, and versioned gallery history.

The default Base URL is `https://www.micuapi.ai` and can be replaced with a compatible endpoint. API keys are stored in the operating system credential vault.

CanvasBridge is an independent third-party project. It is not affiliated with, operated by, representative of, or endorsed by MicuAPI; the author is only a user of the service. Its request-routing and image-processing behavior was informed by the logic documented by [Micu Image MCP](https://docs.micuapi.ai/tools#micu-image-mcp) and [Subaru486desuwa/micu-image-mcp](https://github.com/Subaru486desuwa/micu-image-mcp). The implementation is native Rust/Tauri code and does not embed or run their Python/MCP runtime.

```bash
pnpm install
pnpm tauri dev
pnpm tauri build
```

Real image requests may be billable. Repository tests do not call the image API.

## License

MIT
