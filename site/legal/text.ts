// Small things the legal pages share.

import { readFileSync } from "node:fs";
import { resolve } from "node:path";

const file = (name: string) => resolve(import.meta.dirname, "../..", name);
export const read = (name: string) => readFileSync(file(name), "utf8").replaceAll("\r", "");
/** How large a WebP is. */
export function size(name: string) {
  const data = readFileSync(file(name));
  return [data.readUInt16LE(26) & 0x3fff, data.readUInt16LE(28) & 0x3fff];
}
export const safe = (s: string) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
export const id = (s: string) => s.toLowerCase().match(/[a-z]+/g)!.slice(0, 4).join("-");
export const link = (url: string, name: string) => `<a href="${url}">${safe(name)}</a>`;
