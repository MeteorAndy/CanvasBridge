<div align="center">
  <img src="./assets/canvasbridge-icon.png" alt="CanvasBridge icon" width="112" />
  <h1>CanvasBridge</h1>
  <p>A GPT-Image-2 desktop AIGC workbench for nontechnical creators</p>
  <p>
    <a href="https://github.com/MeteorAndy/CanvasBridge/releases"><img src="https://img.shields.io/badge/version-0.1.0-black?style=flat-square" alt="Version 0.1.0" /></a>
    <img src="https://img.shields.io/badge/platform-Windows-0078D4?style=flat-square" alt="Windows" />
    <img src="https://img.shields.io/badge/Tauri-2-24C8DB?style=flat-square&logo=tauri&logoColor=white" alt="Tauri 2" />
    <a href="./LICENSE"><img src="https://img.shields.io/badge/license-MIT-34A853?style=flat-square" alt="MIT License" /></a>
  </p>
  <p>
    <a href="./README.md">简体中文</a> · <strong>English</strong>
  </p>
  <p>
    <a href="#interface-preview">Interface Preview</a> ·
    <a href="#features">Features</a> ·
    <a href="#download-and-usage">Download</a> ·
    <a href="#personal-referral-and-rebate-disclosure">Referral Disclosure</a> ·
    <a href="#local-development">Development</a> ·
    <a href="#contributing">Contributing</a>
  </p>
</div>

CanvasBridge turns GPT-Image-2 generation, editing, batch processing, and result management into a complete native desktop workflow. It connects to relay services that expose OpenAI-compatible image APIs, allowing creators to work without running Python, maintaining an MCP server, or writing API integration code.

> [!IMPORTANT]
> CanvasBridge is an independent third-party project. It is not affiliated with, operated by, an agent or representative of, or endorsed by MicuAPI. This document contains one clearly disclosed personal referral link that may provide a rebate to the author. Before using any API provider, review its pricing, content policy, and data-handling terms.

## Interface Preview

### Creation Workspace

<img src="./docs/images/canvasbridge-create.png" alt="CanvasBridge creation workspace" width="100%" />

### Horizontal Settings

<img src="./docs/images/canvasbridge-settings.png" alt="CanvasBridge horizontal settings" width="100%" />

> Screenshots were captured from the Windows Release build. The Base URL and gallery path shown in Settings are sanitized examples; no real API key or user directory is displayed.

## Project Goals

OpenAI-compatible relay services can expose GPT-Image-2, but using them often still requires users to understand model identifiers, endpoints, image encodings, retry behavior, and file persistence. CanvasBridge keeps those technical details behind a focused desktop interface for:

- Designers, operators, and content creators who prefer a graphical GPT-Image-2 workflow.
- Users who repeatedly edit images, process batches, or work from multiple references.
- Users of OpenAI-compatible relay services who do not want to maintain scripts or an MCP runtime.
- Users who want generated files, job state, and history to remain local.

## Features

### Four Explicit Workflows

| Workflow | Input | Output and limits |
| --- | --- | --- |
| Text to image | A text prompt | 1-10 images; 2K/4K requests are limited to one image |
| Single-image edit | One source image and an optional same-size alpha PNG mask | One edited image; supports 1K/2K |
| Batch edit | 1-20 source images with one shared instruction | One independent result per source; currently limited to 1K |
| Multi-reference generation | 2-10 reference images | One new image synthesized from the references |

### Models, Sizes, and Output

- Supports `gpt-image-2` and `gpt-image-2-pro`; the Grok image channel is disabled in the current release.
- Includes common 1K, 2K, and 4K presets plus custom dimensions from `256` to `4096` in multiples of eight.
- Infers dimensions from explicit sizes, aspect ratios, orientation hints, and 2K/4K keywords in the prompt.
- Routes 2K/4K requests to `gpt-image-2-pro` automatically and records the routing decision.
- Preserves the provider format or converts output to PNG, JPEG, or WebP locally.
- Treats model quality and JPEG/WebP encoding quality as separate controls.

### Controlled Job Execution

- Shows live elapsed time while a task is running and stores the final duration in result history.
- Supports cancellation, one network retry, upstream rate-limit retries, and retrying only failed items.
- Runs standard 1K work with up to five concurrent operations while using conservative execution for Pro and high-resolution jobs.
- Preserves successful items when another batch item fails and reports a partial-success state.
- Never hides fallback behavior: results retain the fallback reason, effective model, and whether the requested size was honored.

### Local Gallery

- Filters results by prompt, workflow, aspect ratio, time, and favorite state.
- Provides lightbox preview, previous/next navigation, clipboard copy, file reveal, and continued editing.
- Supports multiselect, batch export, and batch deletion; failed exports remain selected for retry.
- Records requested and actual dimensions, format, file size, model, prompt, and job history.
- Saves to the system Pictures `CanvasBridge` directory by default or to a user-selected location.

### Security and Privacy

- Stores API keys in Windows Credential Manager rather than the JSON configuration file.
- Parses Base URLs structurally and rejects embedded credentials, query parameters, and fragments.
- Accepts only validated local PNG, JPEG, and WebP inputs.
- Disables redirects for remote image downloads and enforces private-address checks, trusted-host controls, and a 25 MB response limit.
- Supports direct networking or system/environment proxies; proxy inheritance is disabled by default.
- Keeps images, job history, and gallery indexes in the selected local gallery directory.

## Execution Flow

```mermaid
flowchart LR
    UI["React creation interface"] --> CMD["Tauri command boundary"]
    CMD --> JOB["Rust job and routing service"]
    JOB --> API["OpenAI-compatible image API"]
    JOB --> VAULT["Windows credential vault"]
    JOB --> IO["Image validation and conversion"]
    IO --> GALLERY["Local gallery and job history"]
    GALLERY --> UI
```

The frontend owns workflow state and interaction only. API access, credential retrieval, retries, download validation, image conversion, and result persistence run in the Rust backend, keeping secrets and untrusted remote files out of the WebView.

## Download and Usage

### Install

Windows 10/11 x64 is the primary supported platform. Download the latest NSIS installer or MSI package from [Releases](https://github.com/MeteorAndy/CanvasBridge/releases). If no suitable build is available, follow the source-build instructions below.

### First-Time Setup

1. Obtain a Base URL and API key from an OpenAI-compatible service that supports GPT-Image-2.
2. Start CanvasBridge and enter the Base URL, model name, and API key in the initial setup screen.
3. Select **Test** to confirm that the service is reachable and exposes the expected model family.
4. Choose the gallery directory, response strategy, and network policy, then save the configuration.
5. Return to the creation workspace, select a workflow, size, and output format, and start the job.

The Base URL may be a service root or end in `/v1`; CanvasBridge avoids duplicating the version path. When credentials or the endpoint change, the app checks `/v1/models`. An inconclusive network failure can only be saved as an unverified configuration after explicit user approval.

> [!WARNING]
> Real image requests may be billable. CanvasBridge does not provide API credit and does not replace the provider's billing or content-moderation policies.

## Personal Referral and Rebate Disclosure

If you are looking for a relay service that supports GPT-Image-2, you may evaluate MicuAPI independently. If you decide to use it, you may register through the author's [personal MicuAPI referral link](https://www.micuapi.ai/register?aff=NlKy).

> [!NOTE]
> **Transparent disclosure:** if a user registers and adds credit through the link above, the project author may receive a promotional rebate from MicuAPI. The link is therefore a referral link with a potential financial benefit to the author. This is solely a personal recommendation based on the author's own usage; it is not a warranty, official recommendation, or requirement of CanvasBridge. Apart from this disclosed referral rebate, neither the author nor CanvasBridge has any other financial or commercial relationship with MicuAPI, including affiliation, partnership, agency, representation, or endorsement. Using the link is entirely optional, does not affect any CanvasBridge feature, and CanvasBridge remains compatible with other supported providers.

## API Compatibility

The relay service must implement the relevant OpenAI-style endpoints:

| Endpoint | Purpose |
| --- | --- |
| `GET /v1/models` | Credential and model-family verification |
| `POST /v1/images/generations` | Text-to-image and selected compatible edit flows |
| `POST /v1/images/edits` | Image editing and multi-reference input |
| `POST /v1/chat/completions` | Compatible fallback route when fallback is enabled |

Providers may differ in their support for custom dimensions, masks, multiple image inputs, response formats, and streaming. “OpenAI-compatible” does not guarantee support for every advanced workflow; actual behavior depends on the configured service.

## Local Development

### Requirements

- Node.js `^20.19.0` or `>=22.12.0`
- pnpm
- Rust `1.77.2` or newer
- [Tauri 2 platform prerequisites](https://v2.tauri.app/start/prerequisites/)
- Windows WebView2 and Microsoft C++ Build Tools

### Start the Development Build

```bash
git clone https://github.com/MeteorAndy/CanvasBridge.git
cd CanvasBridge
pnpm install
pnpm tauri dev
```

### Validate and Build

```bash
# Frontend type checking and production build
pnpm build

# Rust checks and tests
cargo check --manifest-path src-tauri/Cargo.toml
cargo test --manifest-path src-tauri/Cargo.toml

# Windows Release installers
pnpm tauri build
```

Build outputs are written to:

```text
src-tauri/target/release/canvasbridge.exe
src-tauri/target/release/bundle/nsis/CanvasBridge_<version>_x64-setup.exe
src-tauri/target/release/bundle/msi/CanvasBridge_<version>_x64_en-US.msi
```

Repository tests do not call the live image API and do not consume API credit.

## Project Structure

```text
CanvasBridge/
├─ src/                    React and TypeScript interface
├─ src-tauri/src/          Rust commands, jobs, networking, image, and gallery logic
├─ src-tauri/icons/        Desktop and installer icons
├─ docs/adr/               Architecture decision records
├─ docs/images/            Real interface screenshots used by the READMEs
├─ README.md               Complete Simplified Chinese documentation
├─ DESIGN.md               Project UI design system
└─ CONTEXT.md              Domain terminology and behavior boundaries
```

## Relationship to Micu Image MCP

CanvasBridge's request routing, size handling, retry/fallback, and result-persistence strategies were informed by the processing logic presented in the [Micu Image MCP documentation](https://docs.micuapi.ai/tools#micu-image-mcp) and [Subaru486desuwa/micu-image-mcp](https://github.com/Subaru486desuwa/micu-image-mcp).

CanvasBridge implements these desktop capabilities in its own React/Rust/Tauri architecture. It does not embed, start, or distribute their Python/MCP runtime. Apart from the personal referral rebate disclosed above, neither the author nor CanvasBridge has any other commercial or financial relationship with MicuAPI or the referenced repository, and there is no official partnership or authorization.

## Contributing

Bug reports, feature proposals, and pull requests are welcome through [Issues](https://github.com/MeteorAndy/CanvasBridge/issues). Before submitting a pull request, run at least `pnpm build` and `cargo test --manifest-path src-tauri/Cargo.toml`. Never include API keys or personal filesystem paths in logs, screenshots, or test fixtures.

## License

CanvasBridge is released under the [MIT License](./LICENSE).
