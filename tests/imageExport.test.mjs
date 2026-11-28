import assert from "node:assert/strict";
import test from "node:test";
import { imageExportFormat, imageExportPath } from "../src/imageExport.ts";

const png = Uint8Array.of(0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a);
const jpeg = Uint8Array.of(0xff, 0xd8, 0xff);
const webp = new TextEncoder().encode("RIFF\0\0\0\0WEBP");

test("identifies PNG, JPEG and WebP from file bytes", () => {
  assert.deepEqual(imageExportFormat(png).extensions, ["png"]);
  assert.deepEqual(imageExportFormat(jpeg).extensions, ["jpg", "jpeg"]);
  assert.deepEqual(imageExportFormat(webp).extensions, ["webp"]);
  assert.throws(() => imageExportFormat(new TextEncoder().encode("RIFF\0\0\0\0WAVE")));
  assert.throws(() => imageExportFormat(new TextEncoder().encode("not an image")));
});

test("corrects missing and incorrect suffixes using the actual image format", () => {
  assert.equal(imageExportPath("old-file.auto", imageExportFormat(png).extensions), "old-file.png");
  assert.equal(imageExportPath("C:\\Gallery.v2\\final.txt", imageExportFormat(jpeg).extensions), "C:\\Gallery.v2\\final.jpg");
  assert.equal(imageExportPath("C:\\Gallery.v2\\final", imageExportFormat(webp).extensions), "C:\\Gallery.v2\\final.webp");
  assert.equal(imageExportPath("/gallery.v2/final.edit.txt", ["png"]), "/gallery.v2/final.edit.png");
});

test("retains recognized suffixes and avoids appending duplicate ones", () => {
  assert.equal(imageExportPath("final.JPEG", ["jpg", "jpeg"]), "final.JPEG");
  assert.equal(imageExportPath("final.png.txt", ["png"]), "final.png");
  assert.equal(imageExportPath("final.PNG. ", ["png"]), "final.PNG");
  assert.throws(() => imageExportPath("C:\\Gallery.v2\\", ["png"]));
});
