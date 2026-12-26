// What happens as you scroll away from the desktop. Each shot says where the camera is and
// what the island does, only from how far you've scrolled, so all of it also goes backwards.

import type { Ask, Note, Shelved, Want } from "./island";
import { EMPH, ease, mix, part } from "./motion";
import { SONGS } from "./songs";
import { answer } from "./sums";

export interface Camera {
  /** How large the island is, if it fits. */
  zoom: number;
  /** Where the middle of the screen's top edge is, as a part of the window. */
  x: number;
  y: number;
  /** How wide the island gets in this shot. */
  wide: number;
  /** From the lit desktop, 0, to only a pool of light around the island, 1. */
  dark: number;
}

/** The pointer: when, where in units from the middle of the edge, and whether it's pressed. */
type Key = [at: number, x: number, y: number, down?: boolean];

interface Shot {
  name: string;
  /** In heights of the window. */
  long: number;
  camera: Camera;
  /** On a narrow window, if that's different. */
  narrow?: Partial<Camera>;
  hand?: Key[];
  want: (p: number) => Want;
}

const base = { volume: 0.6, light: 0.7, playing: true };
const [TIDE, BUS] = SONGS;

const FILES: Shelved[] = [
  { name: "beach.webp", picture: "linear-gradient(160deg,#5b7fc7,#f7b08a 55%,#ffd9a8)" },
  { name: "Invoice.pdf" },
  { name: "logo.svg", picture: "linear-gradient(#ffd4a3,#ff9a66 45%,#ef5b58)" },
  { name: "notes.pdf" },
  { name: "night.jpg", picture: "linear-gradient(200deg,#2c1e6e,#7a4cdc 60%,#e25c96)" },
];

const ASK: Ask = {
  title: "Claude wants to run, in shop",
  detail: "npm test -- --coverage && npm run build",
  answers: ["Allow", "Deny", "In the terminal"],
  claude: true,
};

/** What the wheel of words stops at, and what the island shows then. */
export const WHEEL: [string, (p: number) => Partial<Want> & { note?: Note }][] = [
  ["rain", () => ({ note: { icon: "rain", text: "Rain in 20 minutes", colour: "#73b8ff" } })],
  ["your next meeting", () => ({ note: { icon: "calendar", text: "Standup in 5 min", button: "Join" } })],
  [
    "downloads",
    (p) => ({
      note: {
        icon: "download",
        text: "holiday.zip",
        ring: 0.2 + 0.8 * p,
        end: `${Math.round(20 + 80 * p)}%`,
        colour: "#ffc49a",
      },
    }),
  ],
  ["who’s listening", () => ({ note: { icon: "mic", text: "Discord is listening", colour: "#ffb14a" } })],
  [
    "sums",
    (p) => {
      const typed = "12*8".slice(0, Math.ceil(p * 6));
      return { view: "quick", quick: { typed, ...answer(typed.length > 3 ? typed : "") } };
    },
  ],
  ["your headphones", () => ({ note: { icon: "headphones", text: "Headphones, 80%" } })],
  ["the colour you copied", () => ({ note: { icon: "", text: "#ff9a66 copied", colour: "#ff9a66" } })],
  ["GitHub", () => ({ note: { icon: "github", text: "Checks passed", colour: "#6bd98c" } })],
  ["Caps Lock", () => ({ note: { icon: "caps", text: "Caps Lock is on" } })],
];

export const SHOTS: Shot[] = [
  {
    name: "room",
    long: 1.3,
    camera: { zoom: 0.56, x: 0.5, y: 0.09, wide: 700, dark: 0 },
    narrow: { zoom: 0.62, y: 0.1 },
    want: () => ({ ...base, view: "rest" }),
  },
  {
    name: "lip",
    long: 1.2,
    camera: { zoom: 3.4, x: 0.5, y: 0.26, wide: 190, dark: 1 },
    hand: [
      [0.05, 260, 190],
      [0.4, 150, 90],
      [0.72, 20, 22],
      [0.95, 4, 11],
    ],
    want: (p) => ({ ...base, view: "rest", near: part(p, 0.4, 0.72), over: p > 0.7 }),
  },
  {
    name: "song",
    long: 0.95,
    camera: { zoom: 2.6, x: 0.5, y: 0.26, wide: 290, dark: 1 },
    hand: [
      [0.3, 60, 74],
      [0.9, 40, 24],
    ],
    want: (p) => ({ ...base, view: p < 0.12 ? "rest" : "song", song: TIDE, at: 40 + p * 6 }),
  },
  {
    name: "player",
    long: 1.9,
    camera: { zoom: 1.55, x: 0.68, y: 0.2, wide: 480, dark: 1 },
    narrow: { x: 0.5 },
    hand: [
      [0.02, 40, 24, true],
      [0.12, 40, 24],
      [0.42, 60, 154],
      [0.5, 60, 154, true],
      [0.56, 60, 154],
      [0.8, -40, 116],
      [0.95, -186, 156],
    ],
    want: (p) => {
      const second = p > 0.5;
      return {
        ...base,
        view: p > 0.03 ? "music" : "song",
        song: second ? BUS : TIDE,
        at: second ? (p - 0.5) * 30 : 46 + p * 40,
        shuffle: true,
      };
    },
  },
  {
    name: "lyrics",
    long: 2.2,
    camera: { zoom: 1.3, x: 0.5, y: 0.08, wide: 800, dark: 1 },
    // only the lyrics fit
    narrow: { zoom: 0.8, x: 0.23, y: 0.14, wide: 450 },
    want: (p) => ({ ...base, view: "large", song: TIDE, at: mix(3, 27.5, part(p, 0.12, 0.96)) }),
  },
  {
    name: "split",
    long: 1.8,
    camera: { zoom: 2.5, x: 0.44, y: 0.26, wide: 500, dark: 1 },
    narrow: { x: 0.38 },
    want: (p) => {
      const left = mix(300, 0, part(p, 0.26, 0.72));
      const timer = { label: "Tea", left, total: 300 };
      const on = p > 0.14 && p < 0.9;
      return {
        ...base,
        view: p > 0.72 && on ? "rang" : "song",
        song: TIDE,
        at: 60 + p * 8,
        timer: on ? timer : null,
        side: on && p <= 0.72 ? "timer" : null,
      };
    },
  },
  {
    name: "claude",
    long: 1.7,
    camera: { zoom: 1.55, x: 0.32, y: 0.22, wide: 480, dark: 1 },
    narrow: { x: 0.5 },
    hand: [
      [0.2, 150, 190],
      [0.52, -140, 94],
      [0.58, -140, 94, true],
      [0.64, -140, 94],
      [0.9, -60, 150],
    ],
    want: (p) => {
      if (p < 0.1) return { ...base, view: "note", note: { icon: "claude", text: "shop", ring: 0.36, end: "0:41", colour: "#ffc49a" } };
      if (p < 0.58) return { ...base, view: "asks", ask: ASK };
      const busy = p < 0.82;
      return {
        ...base,
        view: "note",
        note: busy
          ? { icon: "claude", text: "Runs npm test", ring: part(p, 0.56, 0.82), end: `0:${41 + Math.round((p - 0.58) * 60)}`, colour: "#ffc49a" }
          : { icon: "tick", text: "shop is done", colour: "#6bd98c" },
      };
    },
  },
  {
    name: "shelf",
    long: 1.4,
    camera: { zoom: 1.55, x: 0.68, y: 0.22, wide: 480, dark: 1 },
    narrow: { x: 0.5 },
    want: (p) => ({
      ...base,
      view: "shelf",
      files: FILES.slice(0, Math.floor(part(p, 0.16, 0.8) * 5.01)),
    }),
  },
  {
    name: "wheel",
    long: 2.8,
    camera: { zoom: 2.1, x: 0.5, y: 0.16, wide: 460, dark: 1 },
    want: (p) => {
      const at = wheelAt(p);
      const i = Math.min(WHEEL.length - 1, Math.floor(at));
      return { ...base, view: "note", ...WHEEL[i][1](at - i) };
    },
  },
  {
    name: "throw",
    long: 1.9,
    camera: { zoom: 2.2, x: 0.5, y: 0.3, wide: 290, dark: 1 },
    hand: [
      [0.06, 90, 120],
      [0.2, 6, 52],
      [0.24, 6, 52, true],
      [0.34, 6, 42, true],
      [0.4, 6, 6, true],
      [0.46, 40, 60],
      [0.66, 30, 70],
      [0.8, 0, 3],
      [1, 0, 3],
    ],
    want: (p) => ({
      ...base,
      view: "song",
      song: TIDE,
      at: 70 + p * 8,
      handle: p > 0.14 && p < 0.38,
      push: p > 0.24 && p < 0.38 ? part(p, 0.24, 0.38) : undefined,
      thrown: p >= 0.38 && p < 0.86 ? 0.55 : null,
    }),
  },
];

const wheelAt = (p: number) => part(p, 0.08, 0.96) * (WHEEL.length - 0.001);

/** How much there is to scroll, in heights of the window. */
export const LONG = SHOTS.reduce((n, s) => n + s.long, 0);

const starts = SHOTS.map((_, i) => SHOTS.slice(0, i).reduce((n, s) => n + s.long, 0));

const HOME: Camera = { zoom: 1, x: 0.5, y: 0, wide: 0, dark: 0 };

const hands = SHOTS.flatMap((s, i) =>
  (s.hand ?? []).map(([at, x, y, down]) => ({ at: starts[i] + at * s.long, x, y, down: !!down, i })),
);

export interface Take {
  /** Which shot it is, and how far along. */
  index: number;
  name: string;
  p: number;
  camera: Camera;
  want: Want;
  hand: { x: number; y: number; seen: number; down: boolean } | null;
  wheel: number;
}

/** `at` counts heights of the window from where the scrolling starts. */
export function take(at: number, narrow: boolean): Take {
  let index = 0;
  starts.forEach((s, i) => at >= s && (index = i));
  const shot = SHOTS[index];
  const p = part(at, starts[index], starts[index] + shot.long);
  const of = (i: number): Camera =>
    i < 0 ? HOME : { ...SHOTS[i].camera, ...(narrow ? { x: 0.5, ...SHOTS[i].narrow } : {}) };
  const [from, to] = [of(index - 1), of(index)];
  // it moves during the first bit of each shot, and rests for what's left
  const moves = ease(EMPH, part(at - starts[index], 0, index ? 0.62 : 0.95));
  const go = (k: "x" | "y" | "wide" | "dark") => mix(from[k], to[k], moves);
  // sizes feel even when they're multiplied rather than added
  const zoom = from.zoom * (to.zoom / from.zoom) ** moves;
  const camera: Camera = { zoom, x: go("x"), y: go("y"), wide: go("wide"), dark: go("dark") };

  let hand: Take["hand"] = null;
  if (shot.hand) {
    const mine = hands.filter((h) => h.i === index);
    const next = mine.findIndex((h) => h.at > at);
    const [first, last] = [mine[0], mine[mine.length - 1]];
    const [a, b] = next < 0 ? [last, last] : next === 0 ? [first, first] : [mine[next - 1], mine[next]];
    const t = a === b ? 0 : ease(EMPH, part(at, a.at, b.at));
    // whoever was in the shot before is there already
    const before = !!SHOTS[index - 1]?.hand;
    const after = !!SHOTS[index + 1]?.hand;
    const seen = Math.min(
      before ? 1 : part(at, first.at - 0.12, first.at + 0.05),
      after ? 1 : 1 - part(p, 0.93, 1),
    );
    const start = before && next === 0 ? hands.filter((h) => h.i === index - 1).pop()! : null;
    const s = start ? ease(EMPH, part(at, starts[index], first.at)) : 0;
    hand = {
      x: start ? mix(start.x, first.x, s) : mix(a.x, b.x, t),
      y: start ? mix(start.y, first.y, s) : mix(a.y, b.y, t),
      down: b.down && (a.down || t > 0.98) ? true : a.down && t < 0.5,
      seen,
    };
  }
  return { index, name: shot.name, p, camera, want: shot.want(p), hand, wheel: shot.name === "wheel" ? wheelAt(p) : 0 };
}
