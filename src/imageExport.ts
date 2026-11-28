const PNG = { name: "PNG 图像", extensions: ["png"] };
const JPEG = { name: "JPEG 图像", extensions: ["jpg", "jpeg"] };
const WEBP = { name: "WebP 图像", extensions: ["webp"] };

export function imageExportFormat(bytes: Uint8Array) {
  if ([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a].every((byte, index) => bytes[index] === byte)) {
    return PNG;
  }
  if (bytes[0] === 0xff && bytes[1] === 0xd8 && bytes[2] === 0xff) {
    return JPEG;
  }
  if (bytes.length >= 12 &&
      [0x52, 0x49, 0x46, 0x46].every((byte, index) => bytes[index] === byte) &&
      [0x57, 0x45, 0x42, 0x50].every((byte, index) => bytes[index + 8] === byte)) {
    return WEBP;
  }
  throw new Error("无法识别原图格式，仅支持 PNG、JPEG 和 WebP");
}

export function imageExportPath(path: string, extensions: string[]) {
  const filenameStart = Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\")) + 1;
  const filename = path.slice(filenameStart).replace(/[ .]+$/, "");
  if (!filename) throw new Error("请填写图片文件名");
  const dot = filename.lastIndexOf(".");
  if (dot > 0 && extensions.includes(filename.slice(dot + 1).toLowerCase())) {
    return path.slice(0, filenameStart) + filename;
  }

  const stem = dot > 0 ? filename.slice(0, dot) : filename;
  const stemExtension = stem.slice(stem.lastIndexOf(".") + 1).toLowerCase();
  const hasImageExtension = stem.includes(".") && extensions.includes(stemExtension);
  const extension = hasImageExtension ? "" : `.${extensions[0]}`;
  return path.slice(0, filenameStart) + stem + extension;
}
