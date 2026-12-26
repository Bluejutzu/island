// What happens once you step away from the desktop. A scroll goes to the next shot, and the shot
// plays by itself. The camera and the pointer are on springs, so you can go on at any moment.

import type { Ask, Note, Shelved, Want } from "./island";
import { EMPH, Spring, calm, ease, mix, part } from "./motion";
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
  /** How far the room has opened up, with the real pictures in it. */
  room?: number;
}

/** The pointer: when, where in units from the middle of the edge, and whether it's pressed. */
type Key = [at: number, x: number, y: number, down?: boolean];

interface Shot {
  name: string;
  /** How many scrolls it takes to get past it, if that's more than one. */
  stops?: number;
  /** Seconds it plays. After a while it starts over. */
  plays: number;
  /** The moment to show to someone who'd rather not see things move. */
  still: number;
  camera: Camera;
  /** On a narrow window, if that's different. */
  narrow?: Partial<Camera>;
  hand?: Key[];
  /** From how far along it is, the seconds since it began, and the stop within it. */
  want: (p: number, time: number, stop: number) => Want;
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
    plays: 1,
    still: 1,
    camera: { zoom: 0.56, x: 0.5, y: 0.09, wide: 700, dark: 0 },
    narrow: { zoom: 0.62, y: 0.1 },
    want: () => ({ ...base, view: "rest" }),
  },
  {
    name: "lip",
    plays: 3.2,
    still: 0.9,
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
    plays: 3.4,
    still: 1,
    camera: { zoom: 2.6, x: 0.5, y: 0.26, wide: 290, dark: 1 },
    hand: [
      [0.3, 60, 74],
      [0.9, 40, 24],
    ],
    want: (p, time) => ({ ...base, view: p < 0.16 ? "rest" : "song", song: TIDE, at: 40 + time }),
  },
  {
    name: "player",
    plays: 8,
    still: 0.3,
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
    want: (p, time) => {
      const second = p > 0.5;
      return {
        ...base,
        view: p > 0.03 ? "music" : "song",
        song: second ? BUS : TIDE,
        at: second ? time - 4 : 44 + time,
        shuffle: true,
      };
    },
  },
  {
    name: "lyrics",
    plays: 24.5,
    still: 0.4,
    camera: { zoom: 1.3, x: 0.5, y: 0.08, wide: 800, dark: 1 },
    // only the lyrics fit
    narrow: { zoom: 0.8, x: 0.23, y: 0.14, wide: 450 },
    want: (_, time) => ({ ...base, view: "large", song: TIDE, at: 3 + time }),
  },
  {
    name: "split",
    plays: 10,
    still: 0.4,
    camera: { zoom: 2.5, x: 0.44, y: 0.26, wide: 500, dark: 1 },
    narrow: { x: 0.38 },
    want: (p, time) => {
      const left = mix(300, 0, part(p, 0.26, 0.72));
      const timer = { label: "Tea", left, total: 300 };
      const on = p > 0.14 && p < 0.9;
      return {
        ...base,
        view: p > 0.72 && on ? "rang" : "song",
        song: TIDE,
        at: 60 + time,
        timer: on ? timer : null,
        side: on && p <= 0.72 ? "timer" : null,
      };
    },
  },
  {
    name: "claude",
    plays: 9.5,
    still: 0.3,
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
    plays: 5,
    still: 1,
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
    stops: WHEEL.length,
    plays: 2.4,
    still: 1,
    camera: { zoom: 2.1, x: 0.5, y: 0.16, wide: 460, dark: 1 },
    want: (p, _, stop) => ({ ...base, view: "note", ...WHEEL[stop][1](p) }),
  },
  {
    name: "throw",
    plays: 7.5,
    still: 0.1,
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
    want: (p, time) => ({
      ...base,
      view: "song",
      song: TIDE,
      at: 70 + time,
      handle: p > 0.14 && p < 0.38,
      push: p > 0.24 && p < 0.38 ? part(p, 0.24, 0.38) : undefined,
      thrown: p >= 0.38 && p < 0.86 ? 0.55 : null,
    }),
  },
  {
    name: "real",
    plays: 1,
    still: 1,
    camera: { zoom: 0.5, x: 0.5, y: 0.12, wide: 700, dark: 0, room: 1 },
    want: () => ({ ...base, view: "rest" }),
  },
];

/** Every place a scroll stops at. The first is the desktop. */
export const STOPS = [null, ...SHOTS.flatMap((shot) => Array.from({ length: shot.stops ?? 1 }, (_, stop) => ({ shot, stop })))];

const HOME: Camera = { zoom: 1, x: 0.5, y: 0, wide: 0, dark: 0 };
/** Seconds a shot rests before it plays again. */
const RESTS = 2.6;

/** Where the pointer is in a shot by itself. */
function points(keys: Key[], p: number) {
  const next = keys.findIndex((k) => k[0] > p);
  const [a, b] = next < 0 ? [keys.at(-1)!, keys.at(-1)!] : next === 0 ? [keys[0], keys[0]] : [keys[next - 1], keys[next]];
  const t = a === b ? 0 : ease(EMPH, part(p, a[0], b[0]));
  return { x: mix(a[1], b[1], t), y: mix(a[2], b[2], t), down: b[3] && (a[3] || t > 0.98) ? true : !!a[3] && t < 0.5 };
}

export class Story {
  shot = SHOTS[0];
  /** Which of the shot's own stops. */
  stop = 0;
  /** Seconds since it got here, however often the shot has played since. */
  here = 0;
  away = new Spring(0);
  room = new Spring(0);
  readonly hand = { x: 0, y: 0, seen: 0, down: false };
  private at = 0;
  private time = 0;
  private cam = {
    // sizes feel even when they're multiplied rather than added
    zoom: new Spring(0),
    x: new Spring(HOME.x),
    y: new Spring(HOME.y),
    wide: new Spring(HOME.wide),
    dark: new Spring(HOME.dark),
  };
  private seen = new Spring(0);
  /** What's left of where the pointer was when a shot began. */
  private off = { x: new Spring(0), y: new Spring(0) };

  private play() {
    this.time = 0;
    const keys = this.shot.hand;
    if (!keys) return;
    const start = points(keys, 0);
    const from = this.seen.at > 0.1 ? this.hand : start;
    this.off.x.at = from.x - start.x;
    this.off.y.at = from.y - start.y;
  }

  /** `at` counts the stops from the desktop. */
  step(dt: number, at: number, narrow: boolean, first: boolean) {
    if (at !== this.at) {
      this.at = at;
      const s = STOPS[at];
      if (s) [this.shot, this.stop] = [s.shot, s.stop];
      this.here = 0;
      this.play();
    }
    this.here += dt;
    this.time += dt;
    const { plays, still, hand: keys } = this.shot;
    if (this.time > plays + RESTS && !calm()) this.play();

    const c: Camera = at ? { ...this.shot.camera, ...(narrow ? { x: 0.5, ...this.shot.narrow } : {}) } : HOME;
    this.cam.zoom.to = Math.log(c.zoom);
    for (const k of ["x", "y", "wide", "dark"] as const) this.cam[k].to = c[k];
    this.away.to = at ? 1 : 0;
    this.room.to = c.room ?? 0;
    // leaving the screen and opening the room are the long ways
    const slow = this.away.at < 0.9 || !at || Math.abs(this.room.to - this.room.at) > 0.02;
    for (const s of [...Object.values(this.cam), this.away, this.room]) {
      if (calm() || first) s.jump();
      s.step(dt, 0, slow ? 1.5 : 1.05, 0.0004);
    }

    const p = this.p;
    this.seen.to = at && keys && (this.seen.at > 0.5 || p >= keys[0][0] - 0.06 || calm()) ? 1 : 0;
    this.seen.step(dt, 0, 0.4, 0.002);
    for (const o of [this.off.x, this.off.y]) o.step(dt, 0, 0.8, 0.05);
    if (keys) {
      const on = points(keys, calm() ? still : p);
      this.hand.x = on.x + this.off.x.at;
      this.hand.y = on.y + this.off.y.at;
      this.hand.down = on.down;
    }
    this.hand.seen = this.seen.at;
  }

  private get p() {
    return calm() ? this.shot.still : part(this.time, 0, this.shot.plays);
  }

  get want(): Want {
    const time = calm() ? this.shot.still * this.shot.plays : this.time;
    return this.shot.want(this.p, time, this.stop);
  }

  get camera(): Camera {
    const { zoom, x, y, wide, dark } = this.cam;
    return { zoom: Math.exp(zoom.at), x: x.at, y: y.at, wide: wide.at, dark: dark.at };
  }
}