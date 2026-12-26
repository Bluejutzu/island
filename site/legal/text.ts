// Small things the legal pages share.

import { readFileSync } from "node:fs";
import { resolve } from "node:path";

export const read = (file: string) => readFileSync(resolve(import.meta.dirname, "../..", file), "utf8").replaceAll("\r", "");
export const safe = (s: string) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
export const id = (s: string) => s.toLowerCase().match(/[a-z]+/g)!.slice(0, 4).join("-");
export const link = (url: string, name: string) => `<a href="${url}">${safe(name)}</a>`;
