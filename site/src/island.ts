// The island itself. Whoever has one says what it should be with `want`, as often as they
// like, and it finds its own way there. Sizes and places are those of ../../src/brain.rs and
// places.rs, in units of 1/96 inch.

import { Flow, css, type Palette } from "./flow";
import { ON_WINDOWS, SETUP, type Setup, mega } from "./get";
import { type Icon, icon } from "./icons";
import { Fade, Spring, calm, clamp, mix } from "./motion";
import { type Pose, Slime, neck, path, points, type Point } from "./shape";
import { OWN, type Song, clock, sung } from "./songs";

export const TABS = ["home", "music", "going", "shelf", "clock", "controls"] as const;
export type Tab = (typeof TABS)[number];
export type View =
  | Tab
  | "away"
  | "rest"
  | "song"
  | "timer"
  | "note"
  | "large"
  | "asks"
  | "rang"
  | "quick"
  | "hello"
  | "install";

export interface Timer {
  label: string;
  left: number;
  total: number;
}
export interface Chat {
  name: string;
  does: string;
  state: "busy" | "waiting" | "done";
  since: number;
}
export interface Note {
  icon: Icon | "";
  text: string;
  /** At its right end: a number, or a button. */
  end?: string;
  button?: string;
  /** How far something is, as a ring around the icon. */
  ring?: number;
  colour?: string;
}
export interface Ask {
  title: string;
  detail: string;
  answers: string[];
  claude?: boolean;
}
export interface Shelved {
  name: string;
  /** A CSS background, or nothing for the icon of a document. */
  picture?: string;
}

export interface Want {
  view: View;
  /** From 0 to 1, as the pointer gets close to the lip. */
  near?: number;
  over?: boolean;
  /** The dots at the bottom are tabs. */
  tabs?: boolean;
  floating?: boolean;
  song?: Song | null;
  playing?: boolean;
  at?: number;
  shuffle?: boolean;
  repeat?: boolean;
  volume?: number;
  muted?: boolean;
  light?: number;
  mic?: boolean;
  awake?: boolean;
  timer?: Timer | null;
  chat?: Chat | null;
  /** What's on the second island. */
  side?: "song" | "timer" | "chat" | null;
  note?: Note | null;
  ask?: Ask | null;
  files?: Shelved[];
  quick?: { typed: string; icon: Icon; answer: string; hint: string } | null;
  /** The installer on its way, and whether the link was sent instead. */
  setup?: Setup;
  sent?: boolean;
  /** The handle below it is out, someone pushes it that far, or threw it that hard. */
  handle?: boolean;
  push?: number;
  thrown?: number | null;
}

const WIDTH = 440;
/** Half of what's kept free for it to move in. */
const HALF = 500;
export const AMBER = "#ffb14a";
export const GREEN = "#6bd98c";

const at = (l: number, t: number, r: number, b: number) =>
  `style="left:${l}px;top:${t}px;width:${r - l}px;height:${b - t}px"`;
const button = (act: string, name: string, place: string, inside: string, kind = "") =>
  `<button type="button" class="${kind}" data-act="${act}" aria-label="${name}" ${place}>${inside}</button>`;
const around = (x: number, y: number, r: number) => at(x - r, y - r, x + r, y + r);
const words = (kind: string, name: string, place: string, text = "") =>
  `<span class="${kind}" data-t="${name}" ${place}>${text}</span>`;
const bars = (n: number, place: string) =>
  `<span class="bars" data-bars="${n}" ${place}>${"<i></i>".repeat(n)}</span>`;
const both = (a: Icon, b: Icon, size?: number) => icon(a, size) + icon(b, size);
const slide = (act: string, name: string, l: number, r: number, y: number) =>
  `<span class="slide" data-slide="${act}" role="slider" tabindex="0" aria-label="${name}" aria-valuemin="0" aria-valuemax="100" ${at(l, y - 12, r, y + 12)}><b></b></span>`;
const ring = (x: number, y: number, r: number, name: string) =>
  `<svg class="ring" data-ring="${name}" style="left:${x - r - 2}px;top:${y - r - 2}px" width="${2 * r + 4}" height="${2 * r + 4}"><circle cx="${r + 2}" cy="${r + 2}" r="${r}"/><circle cx="${r + 2}" cy="${r + 2}" r="${r}" pathLength="1"/></svg>`;

const VIEWS: Partial<Record<View, [number, string]>> = {
  song: [270, words("small", "title", at(46, 0, 217, 40)) + bars(5, at(229, 11, 256, 29))],
  timer: [124, ring(22, 20, 8, "timer") + words("number amber", "left", at(34, 0, 110, 40))],
  note: [270, `<span class="note"></span>`],
  music: [
    WIDTH,
    words("title", "title", at(108, 31, 296, 57)) +
      words("artist", "artist", at(108, 57, 296, 79)) +
      bars(16, at(310, 23, 420, 61)) +
      button("mute", "Mute", at(304, 68, 328, 90), both("speaker", "muted", 18), "sign") +
      slide("volume", "Volume", 332, 420, 79) +
      words("time", "at", at(20, 102, 60, 122)) +
      slide("seek", "Where in the song", 60, 380, 112) +
      words("time right", "length", at(380, 102, 420, 122)) +
      button("large", "Big player", around(29, 152, 18), icon("large", 16), "sign") +
      button("shuffle", "Shuffle", around(104, 152, 18), icon("shuffle"), "sign") +
      button("previous", "Previous song", around(160, 152, 22), icon("previous", 26), "sign lit") +
      button("toggle", "Play or pause", around(220, 152, 24), both("pause", "play", 32), "sign lit") +
      button("next", "Next song", around(280, 152, 22), icon("next", 26), "sign lit") +
      button("repeat", "Repeat", around(336, 152, 18), icon("repeat"), "sign") +
      `<span class="hint empty" ${at(0, 0, 440, 78)}>Nothing’s playing. Harp has three songs.</span>`,
  ],
  large: [
    760,
    words("title", "title", at(28, 243, 236, 267)) +
      words("artist", "artist", at(28, 267, 236, 288)) +
      slide("seek", "Where in the song", 28, 236, 303) +
      words("time", "at", at(28, 309, 100, 328)) +
      words("time right", "length", at(160, 309, 236, 328)) +
      button("shuffle", "Shuffle", around(40, 356, 17), icon("shuffle"), "sign") +
      button("previous", "Previous song", around(84, 356, 20), icon("previous", 25), "sign lit") +
      button("toggle", "Play or pause", around(132, 356, 23), both("pause", "play", 30), "sign lit") +
      button("next", "Next song", around(180, 356, 20), icon("next", 25), "sign lit") +
      button("repeat", "Repeat", around(224, 356, 17), icon("repeat"), "sign") +
      `<div class="lyrics" ${at(284, 0, 732, 338)}><div></div></div>` +
      words("artist", "then", at(284, 350, 540, 374)) +
      button("mute", "Mute", at(560, 351, 584, 373), both("speaker", "muted", 18), "sign") +
      slide("volume", "Volume", 590, 666, 362) +
      button("small", "Small player", around(720, 362, 16), icon("smaller", 18), "sign"),
  ],
  home: [
    WIDTH,
    button(
      "tab:clock",
      "Timers",
      at(14, 14, 216, 98),
      words("big", "now", at(16, 16, 190, 52)) + words("said", "day", at(17, 52, 200, 72)),
      "card",
    ) +
      `<div class="card" ${at(224, 14, 426, 98)}><svg class="sun" viewBox="-20 -20 40 40" ${around(34, 42, 17)}><circle r="7.5"/><path d="M0-12.5v-3.5M0 12.5v3.5M-12.5 0h-3.5M12.5 0h3.5M-8.8-8.8l-2.5-2.5M8.8 8.8l2.5 2.5M-8.8 8.8l-2.5 2.5M8.8-8.8l2.5-2.5"/></svg>` +
      words("big", "", at(64, 16, 190, 52), "21°") +
      words("said", "", at(65, 52, 200, 72), "12° to 22°, Porto") +
      `</div>`,
  ],
  going: [
    WIDTH,
    `<div class="row" data-row="song" data-act="tab:music"><span class="tiny"></span>${words("label", "title", at(52, 3, 280, 24))}${words("said", "artist", at(52, 22, 280, 42))}${button("toggle", "Play or pause", at(372, 5, 408, 41), both("pause", "play"), "sign")}</div>` +
      `<div class="row" data-row="chat">${ring(25, 23, 14, "chat")}<span class="claude" ${around(25, 23, 9)}>${icon("claude", 18)}</span>${words("label", "chat", at(52, 3, 280, 24))}${words("said", "does", at(52, 22, 280, 42))}${words("number", "since", at(280, 0, 360, 46))}${button("forget", "Close", at(372, 5, 408, 41), icon("close"), "sign")}</div>` +
      `<div class="row" data-row="timer" data-act="tab:clock">${ring(25, 23, 10, "timer")}${words("label", "label", at(52, 3, 280, 24))}${words("said", "", at(52, 22, 280, 42), "Timer")}${words("number amber", "left", at(280, 0, 360, 46))}${button("stop", "Stop", at(372, 5, 408, 41), icon("close"), "sign")}</div>` +
      `<span class="hint empty" ${at(0, 0, 440, 78)}>Nothing’s going on right now.</span>`,
  ],
  shelf: [
    WIDTH,
    words("label", "files", at(20, 11, 200, 35)) +
      button("clear", "Clear", at(362, 11, 424, 35), "Clear", "soft pill") +
      `<div class="tiles"></div>` +
      `<span class="hint empty" ${at(0, 0, 440, 102)}>${icon("shelf", 24)}Drop files here to hold them.</span>`,
  ],
  clock: [
    WIDTH,
    `<div class="idle"><input class="field" aria-label="A timer" placeholder="“tea 5”, “90s”, “10 min”" spellcheck="false" autocomplete="off" ${at(20, 18, 300, 56)}>` +
      button("focus", "Focus", at(310, 18, 420, 56), "Focus", "soft") +
      [1, 5, 10, 25]
        .map((m, i) => {
          const l = 20 + 102.5 * i;
          return button(`timer:${m}`, `${m} min`, at(l, 68, l + 92.5, 104), `${m} min`, "soft low");
        })
        .join("") +
      `</div><div class="running">${words("artist", "label", at(20, 14, 230, 34))}${words("big amber", "left", at(20, 33, 230, 75))}` +
      button("minute", "One more minute", at(240, 24, 330, 66), "+1 min", "soft amber") +
      button("stop", "Stop", at(342, 24, 420, 66), "Stop", "soft") +
      `</div>`,
  ],
  controls: [
    WIDTH,
    button("mute", "Mute", at(14, 18, 46, 46), both("speaker", "muted"), "sign") +
      slide("volume", "Volume", 56, 376, 32) +
      words("number", "volume", at(376, 20, 420, 44)) +
      `<span class="grey" ${at(20, 56, 42, 80)}>${icon("sun")}</span>` +
      slide("light", "Brightness", 56, 376, 68) +
      words("number", "light", at(376, 56, 420, 80)) +
      button(
        "mic",
        "Microphone",
        at(20, 94, 215, 136),
        `${icon("mic", 22)}${words("label", "", at(44, 3, 190, 22), "Microphone")}${words("said", "mic", at(44, 20, 190, 39))}`,
        "chip mic",
      ) +
      button(
        "awake",
        "Keep awake",
        at(225, 94, 420, 136),
        `${icon("cup", 22)}${words("label", "", at(44, 3, 190, 22), "Keep awake")}${words("said", "awake", at(44, 20, 190, 39))}`,
        "chip awake",
      ) +
      `<span class="battery" style="left:20px;top:150px;--full:80%"></span>${words("said", "", at(58, 147, 215, 167), "Headphones, 80%")}` +
      `<span class="battery low" style="left:225px;top:150px;--full:15%"></span>${words("said", "", at(263, 147, 420, 167), "Mouse, 15%")}`,
  ],
  asks: [
    WIDTH,
    `<span class="claude" ${around(33, 27, 11)}>${icon("claude", 22)}</span>` +
      words("title", "asks", at(52, 14, 420, 40)) +
      `<p class="detail" data-t="detail"></p><div class="answers"></div>`,
  ],
  rang: [
    350,
    words("artist", "", at(24, 18, 160, 40), "Time’s up") +
      words("title", "label", at(24, 40, 160, 68)) +
      button("minute", "One more minute", at(164, 24, 250, 68), "+1 min", "soft amber") +
      button("stop", "Stop", at(260, 24, 330, 68), "Stop", "tint"),
  ],
  quick: [
    WIDTH,
    `<span class="grey" ${at(20, 17, 40, 37)}>${icon("sum")}</span><input class="typed" aria-label="Quick bar" placeholder="12*8, 5 km in miles, tea 5" spellcheck="false" autocomplete="off" ${at(52, 8, 420, 46)}>` +
      `<div class="answer" ${at(12, 54, 428, 128)}><span></span>${words("huge", "answer", at(52, 8, 400, 48))}${words("said", "hint", at(53, 46, 400, 66))}</div>`,
  ],
  hello: [
    WIDTH,
    `<span class="tile a" style="left:157px;top:23px;--turn:-14deg">${icon("music")}</span><span class="tile a tinted" style="left:203px;top:15px;--i:1">${icon("shelf")}</span><span class="tile a" style="left:249px;top:23px;--turn:14deg;--i:2">${icon("clock")}</span>` +
      words("heading a", "", at(0, 66, 440, 98), "Welcome to your island") +
      words("hint a", "", at(0, 101, 440, 121), "This one lives in your browser. The real one does more.") +
      button("start", "Start", at(170, 140, 270, 174), "Start", "tint"),
  ],
  install: [
    WIDTH,
    `<img class="a" src="/icon.svg" alt="" ${around(57, 55, 34)}>` +
      words("heading left a", "head", at(106, 24, 424, 56)) +
      words("artist wrap a", "sub", at(106, 57, 416, 96)) +
      `<a class="tint a" data-act="get" href="${SETUP}" ${at(20, 108, 420, 152)}>${icon("download")}<span data-t="go"></span></a>`,
  ],
};

const measure = (() => {
  const g = document.createElement("canvas").getContext("2d")!;
  return (text: string, font: string) => {
    g.font = `${font} "Segoe UI Variable Text", "Segoe UI", "Geist Variable", sans-serif`;
    return g.measureText(text).width;
  };
})();

/** An element where only what's new gets written. */
function set(e: Element, text: string) {
  if (e.textContent !== text) e.textContent = text;
}

interface Shown {
  el: HTMLElement;
  fade: Fade;
}

export class Island {
  el = document.createElement("div");
  on: (act: string, value?: number | string) => void = () => {};
  /** How high each of so many bars is, from who plays. */
  hears: (count: number) => number[] | null = () => null;
  /** Where it is right now, for what's below it. */
  pose: Pose = { width: 57, height: 0, radius: 0, shoulder: 0, gap: 0 };
  /** The colours to light the room with. */
  palette: Palette = OWN;

  private w: Want = { view: "away" };
  private s = [57, 0, 0, 0, 0, 8, 6, 28, 0, 60, 0].map((v) => new Spring(v));
  private strip = new Spring(0);
  private tab = new Spring(0);
  private scroll = new Spring(0);
  private growing = false;
  private views = new Map<View, Shown>();
  private cover = new Fade();
  private second = new Fade();
  private slime = new Slime();
  private flow: Flow;
  private seen = 0;
  private time = Math.random() * 100;
  private heights = new Map<Element, number[]>();
  private q: <T extends Element = HTMLElement>(s: string) => T;
  private lyrics: { song?: Song; lines: HTMLElement[]; mids: number[] } = { lines: [], mids: [] };
  private keys = { note: "", ask: "", files: "", side: "" };
  private noted = 200;
  private asked = 1;
  private lit = "";

  constructor() {
    this.el.className = "isl";
    const three = (kind: string) => `<g class="${kind}"><path/><path/><path/></g>`;
    this.el.innerHTML =
      `<svg class="isl-back" viewBox="-500 0 1000 640" width="1000" height="640" aria-hidden="true">${three("shade")}${three("rim")}${three("body")}</svg>` +
      `<div class="isl-side"><div class="side-in"></div></div>` +
      `<div class="isl-main"><canvas></canvas><div class="views">${Object.entries(VIEWS)
        .map(([k, [w, html]]) => `<div class="v v-${k}" data-v="${k}" style="width:${w}px;margin-left:${-w / 2}px">${html}</div>`)
        .join("")}<button type="button" class="cover" data-act="harp" aria-label="Open the player"></button>` +
      `<div class="tabs"><b></b>${TABS.map((t) => `<button type="button" data-act="tab:${t}" aria-label="${t}"><i></i>${icon(t)}</button>`).join("")}</div></div></div>` +
      `<button type="button" class="handle" aria-label="Throw it at the edge"><i></i></button>`;
    this.q = (s) => this.el.querySelector(s)!;
    this.flow = new Flow(this.q("canvas"));
    for (const el of this.el.querySelectorAll<HTMLElement>("[data-v]"))
      this.views.set(el.dataset.v as View, { el, fade: new Fade() });
    this.listen();
  }

  private listen() {
    this.el.addEventListener("click", (e) => {
      const hit = (e.target as Element).closest<HTMLElement>("[data-act],[data-slide],input");
      if (hit?.dataset.act) this.on(hit.dataset.act);
      else if (!hit) this.on((e.target as Element).closest(".isl-side") ? "swap" : "open");
    });
    this.el.addEventListener("pointerdown", (e) => {
      const el = (e.target as Element).closest<HTMLElement>("[data-slide]");
      if (!el) return;
      el.setPointerCapture(e.pointerId);
      const go = (e: PointerEvent) => {
        const r = el.getBoundingClientRect();
        this.on(el.dataset.slide!, clamp((e.clientX - r.left) / r.width));
      };
      const end = () => {
        el.removeEventListener("pointermove", go);
        el.classList.remove("held");
      };
      el.classList.add("held");
      el.addEventListener("pointermove", go);
      el.addEventListener("pointerup", end, { once: true });
      el.addEventListener("pointercancel", end, { once: true });
      go(e);
    });
    this.el.addEventListener("keydown", (e) => {
      const el = (e.target as Element).closest<HTMLElement>("[data-slide]");
      const by = { ArrowRight: 0.05, ArrowUp: 0.05, ArrowLeft: -0.05, ArrowDown: -0.05 }[e.key];
      if (!el || !by) return;
      e.preventDefault();
      this.on(el.dataset.slide!, clamp(+el.getAttribute("aria-valuenow")! / 100 + by));
    });
    this.q("[data-v=clock] input").addEventListener("keydown", (e) => {
      const field = e.target as HTMLInputElement;
      if ((e as KeyboardEvent).key !== "Enter" || !field.value.trim()) return;
      this.on("typed", field.value);
      field.value = "";
    });
    const typed = this.q<HTMLInputElement>(".typed");
    typed.addEventListener("input", () => this.on("asked", typed.value));
    typed.addEventListener("keydown", (e) => {
      if (e.key === "Enter") this.on("answer", typed.value);
      if (e.key === "Escape") this.on("close");
    });
  }

  want(w: Want) {
    const was = this.w;
    this.w = w;
    if (w.note) this.note(w.note);
    if (w.ask) this.ask(w.ask);
    if (w.song && w.song !== was.song) this.sing(w.song);
    if (w.files) this.shelve(w.files);
    if (w.view === "quick" && was.view !== "quick" && this.el.classList.contains("live"))
      setTimeout(() => this.q<HTMLInputElement>(".typed").focus({ preventScroll: true }), 60);
  }

  /** Straight there, for whoever turned animations off, or before anyone looks. */
  jump() {
    this.aim();
    for (const s of [...this.s, this.strip, this.tab, this.scroll]) s.jump();
    for (const { fade } of this.views.values()) fade.jump();
    this.cover.jump();
    this.second.jump();
    this.slime.jump();
  }

  private high(): number {
    const w = this.w;
    const rows = +!!w.song + +!!w.chat + +!!w.timer;
    switch (w.view) {
      case "music":
        return w.song ? 184 : 78;
      case "home":
        return 104;
      case "going":
        return rows ? 14 + 48 * rows : 78;
      case "shelf":
        return w.files?.length ? 142 : 102;
      case "clock":
        return w.timer ? 88 : 114;
      case "controls":
        return 176;
      default:
        return 0;
    }
  }

  private target(): Pose {
    const w = this.w;
    const [near, on] = [w.near ?? 0, w.over ? 1 : 0];
    const small = (width: number): number[] => [width + 10 * on, 40, 18, 14];
    const page = [WIDTH, this.high() + (w.tabs ? 38 : 16), 36, 22];
    const all: Record<View, number[]> = {
      away: [this.s[0].to * 0.55, 0, 0, 0],
      rest: [104 + 30 * near + 10 * on, 12 + 8 * near + 4 * on, 7 + 4 * near + 2 * on, 5 + 3 * near],
      song: small(270),
      timer: small(124),
      note: small(this.noted),
      large: [760, 392, 40, 24],
      asks: [WIDTH, 104 + 19 * this.asked, 34, 22],
      rang: [350, 92, 34, 22],
      quick: [WIDTH, w.quick?.answer ? 140 : 64, 28, 22],
      hello: [WIDTH, 190, 36, 22],
      install: [WIDTH, 172, 36, 22],
      home: page,
      music: page,
      going: page,
      shelf: page,
      clock: page,
      controls: page,
    };
    if (w.view === "away" && this.away) return this.away;
    const [width, height, radius, shoulder] = all[w.view];
    if (!w.floating || w.view === "away") return { width, height, radius, shoulder, gap: 0 };
    const r = Math.min(radius + 2, height / 2);
    return { width, height, radius: r, shoulder: -r, gap: 10 };
  }

  private away: Pose | null = null;

  private aim() {
    const w = this.w;
    const p = this.target();
    this.away = w.view === "away" ? (this.away ?? p) : null;
    const [width, height] = [this.s[0].to, this.s[1].to];
    if (p.width !== width || p.height !== height)
      this.growing = p.width * p.height >= width * height;
    const off = w.view === "song" ? (p.width - 270) / 2 : 0;
    const art =
      w.view === "large" ? [28, 26, 208] : w.view === "music" ? [20, 20, 72] : [8 + off, 6, 28];
    const middle = { song: 270, timer: 124, note: this.noted, rest: 134 }[w.view as string];
    const out = w.side && middle;
    const side = out
      ? [middle / 2 + (p.shoulder < 0 ? 12 : 26) + 48, 96, w.view === "rest" ? 34 : 40]
      : [0, Math.min(96, p.width * 0.7), p.height * 0.8];
    [p.width, p.height, p.radius, p.shoulder, p.gap, ...art, ...side].forEach(
      (v, i) => (this.s[i].to = v),
    );
    const thrown = w.thrown ?? null;
    if (thrown !== null && !this.slime.off) this.slime.splat(thrown);
    else if (thrown === null && this.slime.off) this.slime.back();
    else if (thrown === null && w.push !== undefined) this.slime.hold(w.push);
    else if (thrown === null) this.slime.letGo();

    for (const [k, v] of this.views) {
      const shown = k === w.view;
      if (shown !== v.fade.shown) {
        v.el.classList.toggle("in", shown);
        v.el.inert = !shown;
      }
      v.fade.show(shown);
    }
    this.cover.show(!!w.song && ["song", "music", "large"].includes(w.view));
    this.second.show(!!out);
    const tab = TABS.indexOf(w.view as Tab);
    this.strip.to = w.tabs && tab >= 0 ? 1 : 0;
    if (tab >= 0) this.tab.to = tab;
  }

  /** One frame. `dt` in seconds. */
  frame(dt: number) {
    dt = Math.min(dt, 0.05);
    this.aim();
    if (calm()) this.jump();
    this.time += this.w.playing === false ? dt * 0.35 : dt;
    const [bounce, length] = this.growing ? [0.3, 0.42] : [0, 0.294];
    this.s.forEach((s, i) => s.step(dt, bounce, i === 1 ? length * 0.92 : length));
    this.strip.step(dt, 0.1, 0.34, 0.002);
    this.tab.step(dt, 0.2, 0.36, 0.002);
    this.slime.step(dt);
    for (const { fade } of this.views.values()) fade.step(dt);
    this.cover.step(dt);
    this.second.step(dt);
    this.shape();
    this.colour(dt);
    this.fill(dt);
  }

  private shape() {
    const v = this.s.map((s) => s.at);
    const p = (this.pose = {
      width: v[0],
      height: Math.max(0, v[1]),
      radius: Math.max(0, v[2]),
      shoulder: v[3],
      gap: v[4],
    });
    const splash = this.slime.splash(p, 490);
    const bend = (all: Point[]) => (splash ? all.map(splash.at) : all);
    const right = (all: Point[]) => all.map(([x, y]): Point => [x + HALF, y]);
    const main = bend(points(p, 0));
    const r = Math.min(20, v[10] * 0.45);
    const q: Pose = {
      width: v[9],
      height: v[10],
      radius: r,
      shoulder: p.shoulder < 0 ? -r : Math.min(14, v[10] * 0.35),
      gap: p.gap,
    };
    const there = v[8] > 1 && p.height > 1;
    const side = there ? bend(points(q, v[8])) : null;
    const join = there && !splash ? neck(p, 0, q, v[8]) : null;
    const gone = p.height < 0.3;
    const all = gone ? ["", "", ""] : [path(main), side ? path(side) : "", join ? path(join) : ""];
    for (const g of this.el.querySelectorAll(".isl-back g"))
      all.forEach((d, i) => g.children[i].setAttribute("d", d));

    const box = this.q(".isl-main");
    box.style.clipPath = gone ? "inset(50%)" : `path("${path(right(main))}")`;
    const beside = this.q(".isl-side");
    beside.style.visibility = side ? "" : "hidden";
    if (side) {
      beside.style.clipPath = `path("${path(right(side))}")`;
      const inside = beside.firstElementChild as HTMLElement;
      inside.style.transform = `translate(${HALF + v[8] - 48}px, ${p.gap}px)`;
      inside.style.opacity = String(this.second.now * (splash?.seen ?? 1));
    }
    const views = this.q(".views");
    views.style.transform = `translateY(${p.gap}px)${splash ? ` scale(${splash.wide}, ${splash.low})` : ""}`;
    views.style.opacity = String(splash?.seen ?? 1);
    for (const { el, fade } of this.views.values()) {
      const seen = fade.now;
      el.style.visibility = seen > 0.004 ? "" : "hidden";
      el.style.opacity = String(seen);
    }
    const cover = this.q(".cover");
    const seen = this.cover.now;
    cover.style.visibility = seen > 0.004 ? "" : "hidden";
    cover.style.opacity = String(seen);
    cover.style.transform = `translate(${HALF - p.width / 2 + v[5]}px, ${v[6]}px)`;
    cover.style.width = cover.style.height = `${v[7]}px`;
    cover.style.borderRadius = `${Math.min(22, v[7] * 0.222)}px`;

    const strip = this.q(".tabs");
    const page = TABS.includes(this.w.view as Tab);
    strip.style.opacity = page ? "1" : "0";
    strip.inert = !page;
    strip.style.transform = `translateY(${p.height - mix(10, 23, this.strip.at)}px)`;
    const o = this.strip.at;
    const x = (i: number) => (i - 2.5) * mix(13, 56, o);
    const mark = strip.firstElementChild as HTMLElement;
    mark.style.transform = `translate(-50%, -50%) translateX(${x(this.tab.at)}px)`;
    mark.style.width = `${mix(14, 48, o)}px`;
    mark.style.height = `${mix(4, 28, o)}px`;
    mark.style.background = `rgb(255 255 255 / ${mix(0.7, 0.16, clamp(o))})`;
    TABS.forEach((_, i) => {
      const b = strip.children[i + 1] as HTMLElement;
      const room = 5 * (1 - o) * clamp(i - this.tab.at, -1, 1);
      b.style.transform = `translate(-50%, -50%) translateX(${x(i) + room}px)`;
      b.style.setProperty("--out", String(clamp(o)));
      b.style.setProperty("--here", String(1 - Math.min(1, Math.abs(this.tab.at - i))));
      b.style.pointerEvents = o > 0.5 ? "" : "none";
    });

    const handle = this.q(".handle");
    handle.classList.toggle("out", !!this.w.handle);
    handle.style.transform = `translate(-50%, ${p.gap + p.height * (splash?.low ?? 1)}px)`;
  }

  private colour(dt: number) {
    const w = this.w;
    const on = (w.song && ["song", "music", "large"].includes(w.view)) || w.view === "install";
    this.seen = calm() ? +!!on : mix(this.seen, on ? 1 : 0, 1 - Math.exp(-dt / 0.16));
    this.palette = w.song && w.view !== "install" ? w.song.palette : OWN;
    const { width, height, gap } = this.pose;
    const canvas = this.q("canvas");
    canvas.style.left = `${HALF - width / 2}px`;
    canvas.style.top = `${gap}px`;
    canvas.style.width = `${width}px`;
    canvas.style.height = `${height}px`;
    canvas.style.opacity = this.seen > 0.01 ? "1" : "0";
    if (this.seen > 0.01 && height > 2)
      this.flow.draw(this.palette, width, height, this.time, this.seen, dt);
    const lit = w.song ? css(w.song.accent) : "";
    if (lit && lit !== this.lit) this.el.style.setProperty("--lit", (this.lit = lit));
  }

  private text(name: string, value: string) {
    for (const e of this.el.querySelectorAll(`[data-t="${name}"]`)) set(e, value);
  }

  private fill(dt: number) {
    const w = this.w;
    this.dance(dt);
    const all = this.el.classList;
    all.toggle("paused", !w.playing);
    all.toggle("shuffled", !!w.shuffle);
    all.toggle("repeats", !!w.repeat);
    all.toggle("muted", !!w.muted || !w.volume);
    all.toggle("silent", !w.song);
    all.toggle("timed", !!w.timer);
    if (w.song) {
      const time = w.at ?? 0;
      this.text("title", w.song.title);
      this.text("artist", w.song.artist);
      this.text("at", clock(time));
      this.text("length", clock(w.song.length));
      this.slid("seek", time / w.song.length);
      this.follow(dt, time);
    }
    this.slid("volume", w.muted ? 0 : (w.volume ?? 0.5));
    this.slid("light", w.light ?? 0.7);
    this.text("volume", String(Math.round((w.muted ? 0 : (w.volume ?? 0.5)) * 100)));
    this.text("light", String(Math.round((w.light ?? 0.7) * 100)));
    this.text("mic", w.mic === false ? "Muted for every app" : "Nobody is listening");
    this.text("awake", w.awake ? "The screen stays on" : "Off");
    this.q(".chip.mic").classList.toggle("on", w.mic === false);
    this.q(".chip.awake").classList.toggle("on", !!w.awake);
    if (w.timer) {
      this.text("left", clock(Math.ceil(w.timer.left)));
      this.text("label", w.timer.label);
      this.rings("timer", w.timer.left / w.timer.total);
    }
    if (w.chat) {
      this.text("chat", w.chat.name);
      this.text("does", w.chat.does);
      this.text("since", clock(w.chat.since));
      this.rings("chat", w.chat.state === "busy" ? 0.36 : 1);
      this.el.dataset.chat = w.chat.state;
    }
    if (w.view === "going") {
      const there = { song: w.song, chat: w.chat, timer: w.timer };
      let y = 10;
      for (const [k, v] of Object.entries(there)) {
        const row = this.q(`[data-row=${k}]`);
        row.hidden = !v;
        row.style.transform = `translateY(${y}px)`;
        if (v) y += 48;
      }
      this.q(".v-going .empty").hidden = y > 10;
      if (w.song) this.q(".tiny").style.backgroundImage = w.song.cover;
    }
    if (w.song) this.q(".cover").style.backgroundImage = w.song.cover;
    if (w.view === "home") {
      const now = new Date();
      this.text("now", now.toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" }));
      this.text("day", now.toLocaleDateString("en", { weekday: "long", month: "long", day: "numeric" }));
    }
    if (w.view === "quick" && w.quick) {
      const field = this.q<HTMLInputElement>(".typed");
      if (field.value !== w.quick.typed) field.value = w.quick.typed;
      this.text("answer", w.quick.answer);
      this.text("hint", w.quick.hint);
      this.q(".answer").style.opacity = w.quick.answer ? "1" : "0";
      const sign = this.q(".answer > span");
      if (sign.dataset.i !== w.quick.icon) {
        sign.dataset.i = w.quick.icon;
        sign.innerHTML = icon(w.quick.icon);
      }
    }
    if (w.view === "install") {
      const { got, part, bytes, size } = w.setup ?? { got: "no", part: 0, bytes: 0, size: 0 };
      const go = this.q<HTMLElement>(".v-install .tint");
      go.dataset.got = got;
      go.style.setProperty("--full", part.toFixed(4));
      this.text("head", got === "yes" ? "It’s in your downloads" : got === "loading" ? "It’s on its way" : "Island");
      this.text(
        "sub",
        got !== "yes" && !w.sent
          ? "Free and open, for Windows 10 and 11."
          : ON_WINDOWS
            ? "Run Island-Setup.exe. If Windows warns you: More info, then Run anyway."
            : "Open the link on a PC with Windows, and it installs from there.",
      );
      const loading = size ? `${mega(bytes)} of ${mega(size)} MB` : "Asking for the newest one";
      const install = got === "yes" ? "Download it again" : got === "loading" ? loading : "Install now";
      this.text("go", ON_WINDOWS ? install : "Send it to your PC");
    }
    this.beside();
  }

  private rings(name: string, part: number) {
    for (const r of this.el.querySelectorAll(`[data-ring=${name}] circle:last-child`))
      r.setAttribute("stroke-dasharray", `${clamp(part, 0, 1).toFixed(4)} 2`);
  }

  private slid(name: string, part: number) {
    for (const e of this.el.querySelectorAll<HTMLElement>(`[data-slide=${name}]`)) {
      e.style.setProperty("--part", clamp(part).toFixed(4));
      e.setAttribute("aria-valuenow", String(Math.round(clamp(part) * 100)));
    }
  }

  private dance(dt: number) {
    const w = this.w;
    for (const e of this.el.querySelectorAll<HTMLElement>("[data-bars]")) {
      if (!e.closest(".in, .side-in")) continue;
      const n = +e.dataset.bars!;
      const was = this.heights.get(e) ?? Array(n).fill(0.12);
      const heard = w.playing ? this.hears(n) : null;
      const t = this.time;
      const now = was.map((h, i) => {
        const beat = Math.exp(-((t * 1.27) % 1) * 3.2) * (1 - i / n);
        const own = Math.abs(Math.sin(t * (2.1 + ((i * 7) % 5) * 0.62) + i * 1.7));
        const made = 0.16 + 0.5 * beat + 0.62 * own * (0.55 + 0.45 * Math.sin(t * 0.9 + i));
        const to = w.playing ? (heard?.[i] ?? clamp(made, 0.14, 1)) : 0.12;
        return mix(h, to, 1 - Math.exp(-dt / (to > h ? 0.045 : 0.13)));
      });
      this.heights.set(e, now);
      now.forEach((h, i) => ((e.children[i] as HTMLElement).style.transform = `scaleY(${h.toFixed(3)})`));
    }
  }

  private sing(song: Song) {
    const box = this.q(".lyrics > div");
    box.innerHTML = song.lines.length
      ? song.lines
          .map((l) => `<p>${l.words ? l.words.split(" ").map((w) => `<span>${w}</span>`).join(" ") : "♪"}</p>`)
          .join("")
      : `<p class="none">Nobody wrote down the lyrics of this one.</p>`;
    this.lyrics = { song, lines: [...box.children] as HTMLElement[], mids: [] };
  }

  /** The words light up as they're sung, and move along. */
  private follow(dt: number, time: number) {
    const w = this.w;
    if (w.view !== "large" || !w.song) return;
    const { lines } = this.lyrics;
    const after = "Next: ";
    this.text("then", after + (w.song.title === "Low Tide" ? "Night Bus" : w.song.title === "Night Bus" ? "Greenhouse" : "Low Tide"));
    if (!w.song.lines.length) {
      this.scroll.to = -110;
    } else {
      if (!this.lyrics.mids.length)
        this.lyrics.mids = lines.map((l) => l.offsetTop + l.offsetHeight / 2);
      const { line, part } = sung(w.song, time);
      this.scroll.to = (this.lyrics.mids[Math.max(0, line)] ?? 0) - 134;
      lines.forEach((l, i) => {
        l.dataset.far = String(Math.min(4, Math.abs(i - line)));
        l.classList.toggle("done", i < line);
        if (i !== line) return;
        const all = [...l.children] as HTMLElement[];
        const letters = all.reduce((n, e) => n + e.textContent!.length + 1, 0);
        let from = 0;
        for (const e of all) {
          const n = e.textContent!.length;
          e.style.setProperty("--sung", `${(clamp((part * letters - from) / n) * 118 - 9).toFixed(1)}%`);
          from += n + 1;
        }
      });
    }
    this.scroll.step(dt, 0, 0.6);
    this.q(".lyrics > div").style.transform = `translateY(${-this.scroll.at}px)`;
  }

  private beside() {
    const kind = this.w.side ?? "";
    if (!kind || kind === this.keys.side) return;
    this.keys.side = kind;
    this.q(".side-in").innerHTML =
      kind === "song"
        ? `<span class="tiny" style="background-image:${this.w.song?.cover.replace(/"/g, "'")}"></span>${bars(5, at(55, 11, 82, 29))}`
        : kind === "timer"
          ? ring(22, 20, 8, "timer") + words("number amber", "left", at(34, 0, 82, 40))
          : ring(22, 20, 12.5, "chat") +
            `<span class="claude" ${around(22, 20, 7.5)}>${icon("claude", 15)}</span>` +
            words("number", "since", at(34, 0, 82, 40));
  }

  private note(n: Note) {
    const key = [n.icon, n.text, n.button, n.colour, n.ring !== undefined, !!n.end].join("|");
    if (key !== this.keys.note) {
      this.keys.note = key;
      const [text, end] = [measure(n.text, "600 15px"), n.end ? 50 : n.button ? 78 : 0];
      const left = n.icon || n.ring !== undefined || n.colour ? 46 : 20;
      this.noted = Math.ceil(left + text + end + 20);
      const sign = n.icon
        ? icon(n.icon, n.ring === undefined ? 20 : 16)
        : n.colour
          ? `<b style="background:${n.colour}"></b>`
          : "";
      const el = this.views.get("note")!.el;
      el.style.width = `${this.noted}px`;
      el.style.marginLeft = `${-this.noted / 2}px`;
      el.style.setProperty("--c", n.colour ?? "#fff");
      el.querySelector(".note")!.innerHTML =
        (n.ring === undefined ? "" : ring(24, 20, 12.5, "note")) +
        `<span class="mark a" ${around(24, 20, 11)}>${sign}</span>` +
        `<span class="a" style="left:${left}px;top:0;height:40px;white-space:nowrap" data-t="note"></span>` +
        (n.end ? words("number", "end", at(this.noted - 62, 0, this.noted - 14, 40)) : "") +
        (n.button ? button("join", n.button, at(this.noted - 80, 7, this.noted - 7, 33), n.button, "tint pill") : "");
      this.text("note", n.text);
      if (this.w.view === "note") {
        el.classList.remove("in");
        void el.offsetWidth;
        el.classList.add("in");
      }
    }
    if (n.ring !== undefined) this.rings("note", n.ring);
    if (n.end) this.text("end", n.end);
  }

  private ask(a: Ask) {
    const key = a.title + a.detail;
    if (key === this.keys.ask) return;
    this.keys.ask = key;
    this.asked = Math.ceil(measure(a.detail, "400 14px") / 380);
    this.text("asks", a.title);
    this.text("detail", a.detail);
    this.views.get("asks")!.el.classList.toggle("plain", !a.claude);
    const wide = (400 - 10 * (a.answers.length - 1)) / a.answers.length;
    const top = 104 + 19 * this.asked - 50;
    this.q(".answers").innerHTML = a.answers
      .map((_, i) => {
        const l = 20 + (wide + 10) * i;
        return `<button type="button" class="${i ? "soft" : "tint"}" ${at(l, top, l + wide, top + 36)}></button>`;
      })
      .join("");
    [...this.q(".answers").children].forEach((b, i) => {
      b.textContent = a.answers[i];
      (b as HTMLElement).dataset.act = `reply:${i}`;
    });
  }

  private shelve(files: Shelved[]) {
    const key = files.map((f) => f.name).join("|");
    if (key === this.keys.files) return;
    const was = this.keys.files.split("|");
    this.keys.files = key;
    this.text("files", files.length === 1 ? "1 file" : `${files.length} files`);
    this.q(".v-shelf").classList.toggle("none", !files.length);
    const box = this.q(".tiles");
    box.innerHTML = "";
    files.slice(-5).forEach((f, i) => {
      const e = document.createElement("div");
      e.className = was.includes(f.name) ? "file" : "file new";
      e.style.left = `${20 + 81 * i}px`;
      e.dataset.file = f.name;
      e.innerHTML = `<span class="look">${f.picture ? "" : icon("pdf", 26)}</span><span class="said"></span><button type="button" aria-label="Take it off" data-act="remove:${f.name}">${icon("close", 12)}</button>`;
      if (f.picture) (e.firstElementChild as HTMLElement).style.background = f.picture;
      e.children[1].textContent = f.name;
      box.append(e);
    });
  }
}
