# GPT Image 2

[中文](#中文) | [English](#english)

## 中文

面向 Micu Image2 与 Grok 图像通道的 Tauri 2 桌面工作台。项目以原生 Rust 后端整合 `micu-image-mcp` 的请求路由、输入校验、重试降级、结果落盘和安全下载逻辑，不会启动 Python 或内嵌 MCP server。

### 能力

- 文生图: Image2 支持 1K/2K/4K，2K/4K 自动切换 `gpt-image-2-pro`；Grok 传递 `n` 并映射分辨率与宽高比。
- 单图编辑: Image2 使用 `/v1/images/edits`，可选同尺寸 alpha PNG 蒙版；Grok 使用 `reference_image`，不支持蒙版。
- 批量编辑: Image2 最多 20 张；1K non-pro 最多 5 并发，pro 串行；Grok 不支持此模式。
- 多图参考: 2-10 张参考图融合为 1 张结果；参考图工作流拒绝 Image2 4K。
- 结果管理: 后端直接保存文件，记录请求/实际尺寸、模型、通道、降级状态和部分失败；失败项可重试。
- 图库: 搜索、模式/比例筛选、收藏、批量导出、删除、灯箱查看和基于结果继续编辑。

### 配置与安全

- 默认 Base URL: `https://www.micuapi.ai`
- 默认图库: 系统图片目录下的 `micu-out`
- Image2 与 Grok 使用独立凭据；API Key 保存在系统凭据库，不写入 JSON 配置。
- 支持自定义 OpenAI 兼容 Base URL、直连或系统/环境代理、URL 优先或 base64 响应策略。
- 本地输入仅接受 PNG/JPEG/WebP，每张最多 4MB；多图参考总计最多 8MB。
- 远端图片下载禁用重定向，执行 SSRF 地址检查，并在读取过程中强制 25MB 上限。
- 自动降级默认开启，降级结果会明确标记；已经成功的结果不会因同一任务的其他项目失败而丢失。

首次启动必须配置 Image2 Key。保存新凭据或更改 Base URL 时，应用会通过 `/v1/models` 验证通道与模型分组；网络故障时可以明确选择保存为未验证配置。

### 开发

```bash
pnpm install
pnpm tauri dev
pnpm tauri build
```

要求 Node.js 18+、pnpm、Rust 工具链和 Tauri 2 的 Windows 构建依赖。真实生成请求可能计费；仓库测试不会调用图像 API。

### 来源

能力与路由行为基于 [Micu Image MCP 文档](https://docs.micuapi.ai/tools#micu-image-mcp) 和 [Subaru486desuwa/micu-image-mcp](https://github.com/Subaru486desuwa/micu-image-mcp)，对照提交 [`996b4c9c2b2ee6d800e63451a3dbb5b9d4955c52`](https://github.com/Subaru486desuwa/micu-image-mcp/commit/996b4c9c2b2ee6d800e63451a3dbb5b9d4955c52) 实现。上游逻辑已按本项目的 Rust/Tauri 边界重写，没有复制其 Python 运行时。

## English

A Tauri 2 desktop workbench for Micu Image2 and Grok image channels. The Rust backend natively implements the routing, validation, retry/fallback, local persistence, and guarded-download behavior of `micu-image-mcp`; it does not embed Python or run an MCP server.

It supports text generation, single-image editing, Image2 batch editing, multi-reference generation, explicit channel credentials in the OS vault, automatic model/size routing, cancellable jobs, partial results, retryable failures, local format conversion, and versioned gallery history.

```bash
pnpm install
pnpm tauri dev
pnpm tauri build
```

Real image requests may be billable. Repository tests do not call the image API. Behavior was ported against upstream commit [`996b4c9c2b2ee6d800e63451a3dbb5b9d4955c52`](https://github.com/Subaru486desuwa/micu-image-mcp/commit/996b4c9c2b2ee6d800e63451a3dbb5b9d4955c52).

## License

MIT
