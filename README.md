<div align="center">
  <img src="./assets/canvasbridge-icon.png" alt="CanvasBridge icon" width="112" />
  <h1>CanvasBridge</h1>
  <p>面向非技术创作者的桌面 AI 图像工作台</p>
  <p>
    <a href="https://github.com/MeteorAndy/CanvasBridge/releases"><img src="https://img.shields.io/badge/version-0.1.0-black?style=flat-square" alt="Version 0.1.0" /></a>
    <img src="https://img.shields.io/badge/platform-Windows-0078D4?style=flat-square" alt="Windows" />
    <img src="https://img.shields.io/badge/Tauri-2-24C8DB?style=flat-square&logo=tauri&logoColor=white" alt="Tauri 2" />
    <a href="./LICENSE"><img src="https://img.shields.io/badge/license-MIT-34A853?style=flat-square" alt="MIT License" /></a>
  </p>
  <p>
    <strong>简体中文</strong> · <a href="./README_EN.md">English</a>
  </p>
  <p>
    <a href="#界面预览">界面预览</a> ·
    <a href="#功能概览">功能概览</a> ·
    <a href="#下载与使用">下载与使用</a> ·
    <a href="#服务推荐与返利披露">服务推荐</a> ·
    <a href="#本地开发">本地开发</a> ·
    <a href="#贡献">贡献</a>
  </p>
</div>

CanvasBridge 将 AI 图像生成、编辑、批处理与结果管理集中在原生桌面应用中，支持 OpenAI 兼容、Google Gemini 和 xAI 图像协议。

> [!IMPORTANT]
> CanvasBridge 是独立第三方项目，与 MicuAPI 不存在隶属、合作、代理、代表或背书关系。本文包含一处已明确披露的个人推荐返利链接；使用任何 API 服务前，请自行确认其计费、内容政策与数据处理条款。

## 界面预览

### 创作工作台

<img src="./docs/images/canvasbridge-create.png" alt="CanvasBridge 创作工作台" width="100%" />

### 横向设置页

<img src="./docs/images/canvasbridge-settings.png" alt="CanvasBridge 横向设置页" width="100%" />

> 截图来自 Windows Release 构建。设置页中的 Base URL 与图库目录已替换为示例值，未展示真实 API Key 或用户目录。

## 项目目标

CanvasBridge 将端点、图片编码、重试和文件保存封装在应用内，服务于以下用户。

- 希望通过图形界面使用 AI 生图模型 的设计师、运营和内容创作者。
- 需要重复执行图片编辑、批量处理和多图参考任务的用户。
- 使用 OpenAI 兼容中转服务，但不希望维护脚本或 MCP 运行时的用户。
- 希望生成结果、任务状态与历史记录都保存在本地的用户。

## 功能概览

### 四种创作工作流

| 工作流 | 输入 | 输出与限制 |
| --- | --- | --- |
| 文生图 | 提示词 | 每次 1-10 张；2K/4K 自动限制为单张 |
| 单图编辑 | 1 张源图，可选同尺寸 alpha PNG 蒙版 | 1 张编辑结果，尺寸上限取决于所选协议和模型 |
| 批量编辑 | 1-20 张源图和一条统一指令 | 每张源图独立产出；当前仅支持 1K |
| 多图参考 | 2-10 张参考图，xAI 上限 5 张 | 融合参考特征并生成 1 张新图 |

### 模型、尺寸与输出

- 每个任务使用设置中的默认模型，或使用在创作页手动填写的本次模型。
- 提供 1K、2K、4K 常用尺寸以及 `256-4096` 范围内、8 的倍数自定义尺寸。
- 自动从提示词中的比例、横竖屏和 2K/4K 关键词推断尺寸。
- 可用尺寸由服务和模型决定。任务保留所选模型，并在结果中记录请求与实际尺寸。
- 输出可保持服务端原格式，也可转换为 PNG、JPEG 或 WebP。
- JPEG/WebP 编码质量与模型质量分别控制，避免概念混淆。

### 可控的任务执行

- 实时显示当前任务已等待时间，并在结果和历史记录中保存总耗时。
- 支持主动取消、网络错误重试、上游限流重试和失败项重试。
- 普通 1K 任务最多 5 路并发；Pro 与高分辨率任务采用更保守的执行策略。
- 批量任务允许部分成功，已完成结果不会因其他项目失败而丢失。
- 降级不会静默发生：结果会记录降级原因、实际模型和尺寸是否兑现。

### 本地图库

- 按关键词、工作流、比例、时间和收藏状态筛选结果。
- 支持灯箱预览、前后切换、复制图片、打开文件位置和继续编辑。
- 在图库卡片、灯箱、生成结果或输入图预览上右键选择「图片另存为」，可按原图编码保存为 PNG、JPEG 或 WebP。
- 支持多选、批量导出和批量删除；导出失败项会保留以便重试。
- 保存请求尺寸、实际尺寸、文件格式、大小、模型、提示词和任务历史。
- 新安装默认保存到系统图片目录下的 `CanvasBridge` 文件夹，也可自行修改。

### 安全与隐私

- API Key 存放在 Windows 系统凭据库，不写入普通 JSON 配置文件。
- Base URL 使用结构化 URL 校验，拒绝内嵌用户名、密码、查询参数和片段。
- 本地输入仅接受经过校验的 PNG、JPEG 和 WebP 文件。
- 远程图片下载禁用重定向，并包含私有地址拦截、可信主机控制和 25 MB 上限。
- 支持直连或系统/环境代理；默认不继承代理设置。
- 图片、任务历史与索引均保存在用户选择的本地图库目录。

## 执行流程

```mermaid
flowchart LR
    UI["React 创作界面"] --> CMD["Tauri 命令边界"]
    CMD --> JOB["Rust 任务与路由服务"]
    JOB --> API["OpenAI 兼容 / Google Gemini / xAI"]
    JOB --> VAULT["Windows 系统凭据库"]
    JOB --> IO["图片校验与格式转换"]
    IO --> GALLERY["本地图库与任务历史"]
    GALLERY --> UI
```

前端只负责工作流状态与交互。API 调用、凭据读取、重试、下载校验、图片转换和结果落盘均由 Rust 后端处理，避免将敏感凭据或不受信任的远程文件暴露给 WebView。

## 下载与使用

### 下载安装

当前重点支持 Windows 10/11 x64。前往 [Releases](https://github.com/MeteorAndy/CanvasBridge/releases) 下载最新的 NSIS 安装程序或 MSI 安装包；若发布页暂无适合你的构建，可按下方步骤从源码构建。

### 首次配置

1. 从服务商获取 API 地址和 API Key。
2. 启动 CanvasBridge，选择对应协议，填写 Base URL 和 API Key。
3. 点击“检索模型”并选择默认模型，也可直接手动输入模型名称并保存。模型列表和生成权限由服务商决定。
4. 选择本地图库目录和网络策略，保存设置后返回创作页。

Base URL 可以填写服务根地址或包含版本路径的地址，例如 OpenAI 的 `/v1`、Gemini 的 `/v1beta`。更换地址或协议时，填写新服务的 API Key。手动配置可保存为未验证状态。

> [!WARNING]
> 真实图片请求可能产生费用。CanvasBridge 不提供 API 额度，也不会代替服务商进行计费或内容审核。

## 服务推荐与返利披露

如果你正在寻找支持 GPT-Image-2 的中转服务，可以自行评估 MicuAPI。决定使用该服务时，可选择通过作者的[个人推荐链接注册 MicuAPI](https://www.micuapi.ai/register?aff=NlKy)。

> [!NOTE]
> **透明披露：**当用户通过上述链接注册并充值后，项目作者可能获得 MicuAPI 提供的一定推广返点，因此该链接属于带有经济收益的推荐链接。本推荐仅代表作者个人使用体验，不构成 CanvasBridge 对该服务的保证、官方推荐或强制要求。除这项已公开的推荐返点外，作者本人及 CanvasBridge 项目与 MicuAPI 不存在其他利益往来，也不存在隶属、合作、代理、代表或背书关系。是否使用该链接完全自愿；不使用该链接不会影响 CanvasBridge 的任何功能，项目也可以连接其他兼容服务。

## 接口兼容性

| 协议 | 模型检索 | 文生图与编辑 |
| --- | --- | --- |
| OpenAI 兼容 | `GET /v1/models` | `POST /v1/images/generations`、`POST /v1/images/edits` |
| Google Gemini | `GET /v1beta/models` | `POST /v1beta/models/{model}:generateContent` |
| xAI | `GET /v1/image-generation-models`，兼容 `GET /v1/models` | `POST /v1/images/generations`、`POST /v1/images/edits` |

Google 官方 Gemini API 提供 Gemini 图像模型。仍提供 Imagen `:predict` 接口的兼容服务可以用于文生图。蒙版、多图输入和尺寸上限由所选协议和模型决定。OpenAI 兼容中转服务可选用 `POST /v1/chat/completions` 作为保留同一模型的回退路径。

## 本地开发

### 环境要求

- Node.js `^20.19.0` 或 `>=22.12.0`
- pnpm
- Rust `1.88` 或更高版本
- [Tauri 2 平台依赖](https://v2.tauri.app/start/prerequisites/)
- Windows WebView2 与 Microsoft C++ Build Tools

### 启动开发环境

```bash
git clone https://github.com/MeteorAndy/CanvasBridge.git
cd CanvasBridge
pnpm install
pnpm tauri dev
```

### 验证与构建

```bash
# 前端类型检查与生产构建
pnpm build

# Rust 检查与测试
cargo check --manifest-path src-tauri/Cargo.toml
cargo test --manifest-path src-tauri/Cargo.toml

# 生成 Windows Release 安装包
pnpm tauri build
```

构建产物位于：

```text
src-tauri/target/release/canvasbridge.exe
src-tauri/target/release/bundle/nsis/CanvasBridge_<version>_x64-setup.exe
src-tauri/target/release/bundle/msi/CanvasBridge_<version>_x64_en-US.msi
```

仓库测试不会调用真实图片 API，也不会产生 API 费用。

## 项目结构

```text
CanvasBridge/
├─ src/                    React + TypeScript 界面
├─ src-tauri/src/          Rust 命令、任务、网络、图片与图库逻辑
├─ src-tauri/icons/        桌面与安装包图标
├─ docs/adr/               关键技术决策记录
├─ docs/images/            README 实际界面截图
├─ README_EN.md            完整英文说明
├─ DESIGN.md               项目 UI 设计规范
└─ CONTEXT.md              领域术语与行为边界
```

## 与 Micu Image MCP 的关系

CanvasBridge 的请求路由、尺寸处理、重试降级和结果保存策略，借鉴了 [Micu Image MCP 文档](https://docs.micuapi.ai/tools#micu-image-mcp) 与 [Subaru486desuwa/micu-image-mcp](https://github.com/Subaru486desuwa/micu-image-mcp) 展示的处理逻辑。

CanvasBridge 使用自己的 React/Rust/Tauri 架构实现这些桌面能力，不嵌入、不启动也不分发其 Python/MCP 运行时。除前文已公开的个人推荐返点外，项目作者及 CanvasBridge 与 MicuAPI 或上述仓库不存在其他商业或利益关系，也不存在官方合作或授权关系。

## 贡献

欢迎通过 [Issues](https://github.com/MeteorAndy/CanvasBridge/issues) 报告问题或提出建议，也欢迎提交 Pull Request。提交前请至少运行 `pnpm build` 与 `cargo test --manifest-path src-tauri/Cargo.toml`，并避免在日志、截图或测试数据中提交 API Key 和个人路径。

## 许可证

本项目基于 [MIT License](./LICENSE) 开源。
