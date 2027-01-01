// Two made-up songs: their covers, colours and words.

import type { Colour, Palette } from "./flow";

export interface Line {
  at: number;
  words: string;
}

export interface Song {
  title: string;
  artist: string;
  length: number;
  cover: string;
  palette: Palette;
  accent: Colour;
  lines: Line[];
}

const rgb = (hex: string): Colour =>
  [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255) as Colour;
export const palette = (...all: string[]) => all.map(rgb) as Palette;
const cover = (body: string) =>
  `url("data:image/svg+xml,${encodeURIComponent(
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 300 300">${body}</svg>`,
  )}")`;

const wave = (top: number) => {
  let d = `M0 300V${top}`;
  for (let x = 0; x <= 300; x += 10) d += `L${x} ${(top + 14 * Math.sin(x / 40)).toFixed(1)}`;
  return d + "V300Z";
};

const windows = (() => {
  let all = "";
  for (let i = 0; i < 5; i++)
    all += `<rect x="${34 + i * 49}" y="140" width="38" height="46" rx="7" fill="${i === 3 ? "#e25c96" : "#f6c448"}"/>`;
  return all;
})();

export const SONGS: Song[] = [
  {
    title: "Low Tide",
    artist: "Harbour Lights",
    length: 214,
    cover: cover(
      `<path fill="#ffc49a" d="M0 0h300v300H0z"/><circle cx="190" cy="140" r="70" fill="#ff8a5c"/><path fill="#1f7680" d="${wave(185)}"/><path fill="#12383f" d="${wave(240)}"/>`,
    ),
    palette: palette("#ffc49a", "#ff8a5c", "#1f7680", "#12383f"),
    accent: rgb("#ffa67d"),
    lines: [
      { at: 0.5, words: "The harbour lights go on one by one" },
      { at: 4, words: "Nobody’s counting them but me" },
      { at: 8, words: "Salt on the window, a radio playing somebody else’s summer" },
      { at: 12.5, words: "And the tide comes in and the tide goes out" },
      { at: 16.5, words: "Slow as a letter" },
      { at: 20, words: "" },
      { at: 24, words: "I kept your number in a coat I never wear" },
      { at: 28, words: "One of these days it’s going to rain" },
      { at: 32, words: "" },
    ],
  },
  {
    title: "Night Bus",
    artist: "Odd Weather",
    length: 187,
    cover: cover(
      `<path fill="#2c1e6e" d="M0 0h300v300H0z"/><circle cx="236" cy="62" r="26" fill="#fff1c9"/><rect x="18" y="112" width="264" height="124" rx="26" fill="#7a4cdc"/>${windows}<path fill="#1a1147" d="M0 232h300v68H0z"/><circle cx="84" cy="236" r="24" fill="#0e0930"/><circle cx="216" cy="236" r="24" fill="#0e0930"/>`,
    ),
    palette: palette("#e25c96", "#7a4cdc", "#f6c448", "#3a28a0"),
    accent: rgb("#f8cf6a"),
    lines: [
      { at: 1, words: "Last stop, everybody out but me" },
      { at: 5, words: "The driver hums a song I used to know" },
      { at: 10, words: "Every window is a small bright room" },
      { at: 15, words: "And I’m nobody’s neighbour, going home" },
      { at: 20, words: "" },
      { at: 25, words: "Count the lamps until they run together" },
      { at: 30, words: "" },
    ],
  },
];

/** The colours of the icon, for when it's about the island itself. */
export const OWN = palette("#ffd4a3", "#ff9a66", "#ef5b58", "#c43d6b");
/** The blues of Windows' own logo. */
export const WINDOWS = palette("#3fa9ff", "#0078d4", "#1590f0", "#3355e0");

/** Which line it is, and how much of it has been sung. */
export function sung(song: Song, time: number) {
  let line = -1;
  song.lines.forEach((l, i) => l.at <= time && (line = i));
  if (line < 0) return { line, part: 0 };
  const next = song.lines[line + 1]?.at ?? Infinity;
  const takes = Math.min(3, (next - song.lines[line].at) * 0.85);
  return { line, part: Math.min(1, (time - song.lines[line].at) / takes) };
}

export const clock = (s: number) => {
  const all = Math.max(0, Math.floor(s));
  return `${Math.floor(all / 60)}:${String(all % 60).padStart(2, "0")}`;
};
