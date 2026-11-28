import { invoke } from "@tauri-apps/api/core";

export type Workflow = "generate" | "edit" | "batch_edit" | "multi_reference";
export type Channel = "image2" | "grok";
export type ImageProtocol = "openai" | "gemini" | "xai";
export type JobStatus = "completed" | "partially_completed" | "failed" | "cancelled";

export const IMAGE_PROTOCOLS = {
  openai: { label: "OpenAI 兼容", baseUrl: "https://www.micuapi.ai" },
  gemini: { label: "Google Gemini", baseUrl: "https://generativelanguage.googleapis.com" },
  xai: { label: "xAI Grok", baseUrl: "https://api.x.ai" },
} satisfies Record<ImageProtocol, { label: string; baseUrl: string }>;

export interface PublicConfig {
  protocol: ImageProtocol;
  base_url: string;
  image2_model: string;
  grok_model: string;
  grok_size_mode: "contain" | "cover" | "stretch" | "backend";
  gallery_dir: string | null;
  use_shell_proxy: boolean;
  response_format: "auto" | "url" | "b64_json";
  allow_fallback: boolean;
  trusted_download_hosts: string[];
  allow_fake_ip_download: boolean;
  image2_verification: string;
  grok_verification: string;
  image2_key_configured: boolean;
  grok_key_configured: boolean;
}

type ConfigUpdate = Omit<PublicConfig, "image2_key_configured" | "grok_key_configured"> & {
  image2_key: string | null;
  delete_image2_key: boolean;
};

interface ModelDiscoveryRequest {
  protocol: ImageProtocol;
  baseUrl: string;
  keyOverride: string | null;
  useShellProxy: boolean;
}

interface ModelDiscoveryResult {
  models: string[];
  message: string;
}

export function getConfig() {
  return invoke<PublicConfig>("get_config");
}

export function saveConfig(request: ConfigUpdate) {
  return invoke<PublicConfig>("save_config", { request });
}

export function discoverModels(request: ModelDiscoveryRequest) {
  return invoke<ModelDiscoveryResult>("test_channel", { channel: "image2", ...request });
}

export interface ImageJobRequest {
  workflow: Workflow;
  channel: Channel;
  prompt: string;
  inputPaths: string[];
  maskPath: string | null;
  size: string | null;
  count: number;
  model: string | null;
  modelQuality: string | null;
  outputFormat: "auto" | "png" | "jpeg" | "webp";
  encodingQuality: number;
  moderation: string | null;
  inputFidelity: boolean;
  allowFallback: boolean | null;
}

export interface SavedResult {
  id: string;
  job_id: string;
  path: string;
  filename: string;
  format: string;
  requested_size: string;
  actual_size: string;
  size_bytes: number;
  size_honored: boolean;
  used_fallback: boolean;
}

export interface JobItemOutcome {
  index: number;
  input_path: string | null;
  status: string;
  result: SavedResult | null;
  error: string | null;
}

export interface ImageJobResponse {
  job_id: string;
  status: JobStatus;
  workflow: Workflow;
  channel: Channel;
  model: string;
  requested_size: string;
  duration_ms: number;
  items: JobItemOutcome[];
  notes: string[];
  errors: string[];
}

export interface JobProgress {
  jobId: string;
  completed: number;
  total: number;
  message: string;
}

export const WORKFLOW_LABELS: Record<Workflow, string> = {
  generate: "文生图",
  edit: "单图编辑",
  batch_edit: "批量编辑",
  multi_reference: "多图参考",
};

export const SIZE_OPTIONS = [
  ["auto", "自动"],
  ["1024x1024", "1K · 1:1"],
  ["1536x1024", "1K · 3:2"],
  ["1024x1536", "1K · 2:3"],
  ["1280x720", "1K · 16:9"],
  ["720x1280", "1K · 9:16"],
  ["2048x2048", "2K · 1:1"],
  ["2048x1152", "2K · 16:9"],
  ["1152x2048", "2K · 9:16"],
  ["3840x2160", "4K · 16:9"],
  ["2160x3840", "4K · 9:16"],
  ["custom", "自定义"],
] as const;
