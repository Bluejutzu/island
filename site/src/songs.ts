// Three made-up songs: their covers, colours, words, and what sound.ts plays for them.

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
  bpm: number;
  chords: number[][];
  /** One for each sixteenth: which note of the chord is plucked, or a dot. */
  pluck: string;
  drums: { kick: string; hat: string; snap: string };
}

const rgb = (hex: string): Colour =>
  [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255) as Colour;
const palette = (...all: string[]) => all.map(rgb) as Palette;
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
    bpm: 76,
    chords: [
      [50, 57, 61, 64, 66],
      [47, 54, 57, 62, 66],
      [43, 50, 54, 59, 62],
      [45, 52, 55, 59, 64],
    ],
    pluck: "0..2..4...3.1...",
    drums: { kick: "x.......x.x.....", hat: "..x...x...x...x.", snap: "....x.......x..." },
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
    bpm: 92,
    chords: [
      [45, 52, 55, 60, 64],
      [41, 48, 52, 57, 60],
      [48, 55, 59, 64, 67],
      [43, 50, 53, 59, 62],
    ],
    pluck: "0.3.4.2.1.3.4.3.",
    drums: { kick: "x.....x.x.......", hat: "x.x.x.x.x.x.x.xx", snap: "....x.......x..." },
  },
  {
    title: "Greenhouse",
    artist: "Paper Fern",
    length: 241,
    cover: cover(
      `<path fill="#cfe8a0" d="M0 0h300v300H0z"/><path fill="#7ed6a0" d="M150 40c70 60 90 150 0 260C60 190 80 100 150 40z"/><path fill="#18705a" d="M40 120c80 10 120 80 110 180C60 290 20 210 40 120zM260 120c-80 10-120 80-110 180 90-10 130-90 110-180z"/><circle cx="150" cy="96" r="24" fill="#f08296"/>`,
    ),
    palette: palette("#7ed6a0", "#18705a", "#f08296", "#cfe8a0"),
    accent: rgb("#9fe8b8"),
    lines: [],
    bpm: 68,
    chords: [
      [48, 55, 59, 62, 67],
      [52, 55, 59, 62, 66],
      [41, 48, 52, 57, 64],
      [43, 50, 57, 60, 64],
    ],
    pluck: "4...2...3..1..0.",
    drums: { kick: "x.........x.....", hat: "......x.......x.", snap: "........x......." },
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
