// What comes of something typed into the quick bar, or into the field for a timer.

import type { Icon } from "./icons";
import type { Timer } from "./island";

export function timerOf(typed: string): Timer | null {
  const m = typed.trim().match(/^([a-z ]*?)\s*(\d+(?:[.,]\d+)?)\s*(s|sec|seconds?|m|min|minutes?|h|hours?)?$/i);
  if (!m) return null;
  const by = /^s/i.test(m[3] ?? "") ? 1 : /^h/i.test(m[3] ?? "") ? 3600 : 60;
  const total = Math.round(parseFloat(m[2].replace(",", ".")) * by);
  if (total < 1 || total > 86400) return null;
  const name = m[1].trim();
  return { label: name ? name[0].toUpperCase() + name.slice(1) : "Timer", left: total, total };
}

function sum(typed: string): number | null {
  const s = typed.replace(/\s/g, "").replace(/[x×]/g, "*").replace(/÷/g, "/").replace(/,/g, ".");
  if (!/^[\d.+\-*/()]+$/.test(s) || !/\d[+\-*/]/.test(s)) return null;
  let i = 0;
  const one = (): number => {
    if (s[i] === "-") return i++, -one();
    if (s[i] === "(") {
      i++;
      const v = add();
      return s[i++] === ")" ? v : NaN;
    }
    const m = s.slice(i).match(/^\d*\.?\d+/);
    if (!m) return NaN;
    i += m[0].length;
    return +m[0];
  };
  const times = () => {
    let v = one();
    while (s[i] === "*" || s[i] === "/") v = s[i++] === "*" ? v * one() : v / one();
    return v;
  };
  const add = () => {
    let v = times();
    while (s[i] === "+" || s[i] === "-") v = s[i++] === "+" ? v + times() : v - times();
    return v;
  };
  const v = add();
  return i === s.length && Number.isFinite(v) ? v : null;
}

const UNITS: Record<string, [string, number]> = {
  km: ["m", 1000],
  m: ["m", 1],
  cm: ["m", 0.01],
  miles: ["m", 1609.344],
  mile: ["m", 1609.344],
  mi: ["m", 1609.344],
  ft: ["m", 0.3048],
  inch: ["m", 0.0254],
  inches: ["m", 0.0254],
  kg: ["g", 1000],
  g: ["g", 1],
  lb: ["g", 453.592],
  oz: ["g", 28.3495],
};

const tidy = (v: number) => String(+v.toFixed(Math.abs(v) < 10 ? 3 : 2));

export function answer(typed: string): { icon: Icon; answer: string; hint: string } {
  const t = typed.trim();
  if (!t) return { icon: "sum", answer: "", hint: "" };
  const v = sum(t);
  if (v !== null) return { icon: "sum", answer: tidy(v), hint: "Enter copies it" };
  const u = t.match(/^([\d.,]+)\s*([a-z]+)\s+(?:in|to)\s+([a-z]+)$/i);
  if (u) {
    const [a, b] = [UNITS[u[2].toLowerCase()], UNITS[u[3].toLowerCase()]];
    if (a && b && a[0] === b[0])
      return {
        icon: "sum",
        answer: `${tidy((parseFloat(u[1].replace(",", ".")) * a[1]) / b[1])} ${u[3]}`,
        hint: "Enter copies it",
      };
  }
  const timer = /[a-z]/i.test(t) ? timerOf(t) : null;
  if (timer) return { icon: "clock", answer: timer.label, hint: `Enter starts it, for ${span(timer.total)}` };
  if (/^(next|play|pause)( song)?$/i.test(t))
    return { icon: "music", answer: t[0].toUpperCase() + t.slice(1), hint: "Enter does it" };
  return { icon: "note", answer: t.length > 26 ? t.slice(0, 25) + "…" : t, hint: "Enter keeps it as a note" };
}

export const span = (s: number) =>
  s % 3600 === 0 ? `${s / 3600} h` : s % 60 === 0 ? `${s / 60} min` : `${s} seconds`;
