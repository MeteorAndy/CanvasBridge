import { save } from "@tauri-apps/plugin-dialog";
import { readFile, writeFile } from "@tauri-apps/plugin-fs";
import { imageExportFormat, imageExportPath } from "./imageExport";

export async function saveImageAs(source: string) {
  const bytes = await readFile(source);
  const format = imageExportFormat(bytes);
  const filename = source.split(/[\\/]/).pop() || "image";
  const path = await save({
    title: "另存为图片",
    defaultPath: imageExportPath(filename, format.extensions),
    filters: [format],
  });
  if (!path) return;
  const target = imageExportPath(path, format.extensions);
  // The native dialog confirms overwrites for the selected path only.
  await writeFile(target, bytes, { createNew: target !== path });
}
