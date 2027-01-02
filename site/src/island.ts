// The island itself. Whoever has one says what it should be with `want`, as often as they
// like, and it finds its own way there. Sizes and places are those of ../../src/shape/brain.rs and
// places.rs, in units of 1/96 inch.

import { Flow, css, type Palette } from "./flow";
import { ON_WINDOWS, SETUP, type Setup, mega } from "./get";
import { type Icon, icon } from "./icons";
import { Fade, Spring, calm, clamp, mix } from "./motion";
import { type Pose, Slime, neck, path, points, type Point } from "./shape";
import { OWN, SONGS, type Song, clock, sung } from "./songs";

export type View = "rest" | "song" | "note" | "music" | "large" | "shelf" | "asks" | "rang" | "quick" | "install";

/** Its pages have dots at the bottom. How many there are, and which one each view is. */
const PAGES = 6;
const PAGE: Partial<Record<View, number>> = { music: 1, shelf: 3 };

export interface Timer {
  label: string;
  left: number;
  total: number;
}
export interface Note {
  icon: Icon | "";
  /** That of an app instead, as SVG. */
  mark?: string;
  text: string;
  /** At its right end: a number, or a button. */
  end?: string;
  button?: string;
  /** Where it comes from, in grey at its right end. */
  from?: string;
  /** What a click opens. */
  link?: string;
  /** How far something is, as a ring around the icon. */
  ring?: number;
  colour?: string;
}
export interface Ask {
  title: string;
  detail: string;
  answers: string[];
  /** Whoever asks, if it isn't Claude. */
  mark?: string;
  colour?: string;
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
  song?: Song | null;
  /** The icon of the app it's from, as HTML. */
  badge?: string;
  at?: number;
  shuffle?: boolean;
  volume?: number;
  timer?: Timer | null;
  /** What's on the second island. */
  side?: "timer" | "next" | null;
  /** The song that comes after this one. */
  next?: Song;
  note?: Note | null;
  ask?: Ask | null;
  files?: Shelved[];
  quick?: { typed: string; answer: string; hint: string } | null;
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

const at = (l: number, t: number, r: number, b: number) =>
  `style="left:${l}px;top:${t}px;width:${r - l}px;height:${b - t}px"`;
const around = (x: number, y: number, r: number) => at(x - r, y - r, x + r, y + r);
/** Looks like a button. Nobody can click these. */
const button = (kind: string, place: string, inside: string) => `<div class="${kind}" ${place}>${inside}</div>`;
const words = (kind: string, name: string, place: string, text = "") =>
  `<span class="${kind}" data-t="${name}" ${place}>${text}</span>`;
const bars = (n: number, place: string) =>
  `<span class="bars" data-bars="${n}" ${place}>${"<i></i>".repeat(n)}</span>`;
const slide = (name: string, l: number, r: number, y: number) =>
  `<span class="slide" data-slide="${name}" ${at(l, y - 12, r, y + 12)}><b></b></span>`;
const ring = (x: number, y: number, r: number, name: string) =>
  `<svg class="ring" data-ring="${name}" style="left:${x - r - 2}px;top:${y - r - 2}px" width="${2 * r + 4}" height="${2 * r + 4}"><circle cx="${r + 2}" cy="${r + 2}" r="${r}"/><circle cx="${r + 2}" cy="${r + 2}" r="${r}" pathLength="1"/></svg>`;

const VIEWS: Partial<Record<View, [number, string]>> = {
  song: [270, words("small", "title", at(46, 0, 217, 40)) + bars(5, at(229, 11, 256, 29))],
  note: [270, `<span class="note"></span>`],
  music: [
    WIDTH,
    words("title", "title", at(108, 31, 296, 57)) +
      words("artist", "artist", at(108, 57, 296, 79)) +
      bars(16, at(310, 23, 420, 61)) +
      button("sign", at(304, 68, 328, 90), icon("speaker", 18)) +
      slide("volume", 332, 420, 79) +
      words("time", "at", at(20, 102, 60, 122)) +
      slide("seek", 60, 380, 112) +
      words("time right", "length", at(380, 102, 420, 122)) +
      button("sign", around(29, 152, 18), icon("large", 16)) +
      button("sign shuffle", around(104, 152, 18), icon("shuffle")) +
      button("sign lit", around(160, 152, 22), icon("previous", 26)) +
      button("sign lit", around(220, 152, 24), icon("pause", 32)) +
      button("sign lit", around(280, 152, 22), icon("next", 26)) +
      button("sign", around(336, 152, 18), icon("repeat")),
  ],
  large: [
    760,
    words("title", "title", at(28, 243, 236, 267)) +
      words("artist", "artist", at(28, 267, 236, 288)) +
      slide("seek", 28, 236, 303) +
      words("time", "at", at(28, 309, 100, 328)) +
      words("time right", "length", at(160, 309, 236, 328)) +
      button("sign shuffle", around(40, 356, 17), icon("shuffle")) +
      button("sign lit", around(84, 356, 20), icon("previous", 25)) +
      button("sign lit", around(132, 356, 23), icon("pause", 30)) +
      button("sign lit", around(180, 356, 20), icon("next", 25)) +
      button("sign", around(224, 356, 17), icon("repeat")) +
      `<div class="lyrics" ${at(284, 0, 732, 338)}><div></div></div>` +
      words("artist", "then", at(284, 350, 540, 374)) +
      button("sign", at(560, 351, 584, 373), icon("speaker", 18)) +
      slide("volume", 590, 666, 362) +
      button("sign", around(720, 362, 16), icon("smaller", 18)),
  ],
  shelf: [
    WIDTH,
    words("label", "files", at(20, 11, 200, 35)) +
      button("soft pill", at(362, 11, 424, 35), "Clear") +
      `<div class="tiles"></div>` +
      `<span class="hint empty" ${at(0, 0, 440, 102)}>${icon("shelf", 24)}Drop files here to hold them.</span>`,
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
      button("soft amber", at(164, 24, 250, 68), "+1 min") +
      button("tint", at(260, 24, 330, 68), "Stop"),
  ],
  quick: [
    WIDTH,
    `<span class="grey" ${at(20, 17, 40, 37)}>${icon("sum")}</span><input class="typed" placeholder="12*8, 5 km in miles, tea 5" readonly tabindex="-1" ${at(52, 8, 420, 46)}>` +
      `<div class="answer" ${at(12, 54, 428, 128)}><span>${icon("sum")}</span>${words("huge", "answer", at(52, 8, 400, 48))}${words("said", "hint", at(53, 46, 400, 66))}</div>`,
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
  /** The colours to light the room with. */
  palette: Palette = OWN;

  private w: Want = { view: "rest" };
  private s = [57, 0, 0, 0, 8, 6, 28, 0, 60, 0].map((v) => new Spring(v));
  private page = new Spring(0);
  private scroll = new Spring(0);
  private pose = { width: 0, height: 0 };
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
  private keys = { note: "", ask: "", files: "" };
  /** How wide the note is. */
  noted = 200;
  private asked = 1;
  private lit = "";

  constructor() {
    this.el.className = "isl";
    const three = (kind: string) => `<g class="${kind}"><path/><path/><path/></g>`;
    this.el.innerHTML =
      `<svg class="isl-back" viewBox="-500 0 1000 640" width="1000" height="640" aria-hidden="true">${three("shade")}${three("rim")}${three("body")}</svg>` +
      `<div class="isl-side"><div class="side-in">${ring(22, 20, 8, "timer")}${words("number amber", "left", at(34, 0, 82, 40))}<span class="print" ${at(8, 6, 36, 34)}></span>${words("title small", "coming", at(46, 0, 220, 40))}</div></div>` +
      `<div class="isl-main"><canvas></canvas><div class="views">${Object.entries(VIEWS)
        .map(([k, [w, html]]) => `<div class="v v-${k}" data-v="${k}" style="width:${w}px;margin-left:${-w / 2}px">${html}</div>`)
        .join("")}<div class="cover"><span class="badge"></span></div>` +
      `<div class="dots"><b></b>${"<i></i>".repeat(PAGES)}</div></div></div>` +
      `<div class="handle"><i></i></div>`;
    this.q = (s) => this.el.querySelector(s)!;
    this.flow = new Flow(this.q("canvas"));
    for (const el of this.el.querySelectorAll<HTMLElement>("[data-v]"))
      this.views.set(el.dataset.v as View, { el, fade: new Fade() });
  }

  want(w: Want) {
    const was = this.w;
    this.w = w;
    if (w.note) this.note(w.note);
    if (w.ask) this.ask(w.ask);
    if (w.song && w.song !== was.song) this.sing(w.song);
    if (w.badge !== was.badge) this.q(".badge").innerHTML = w.badge ?? "";
    if (w.files) this.shelve(w.files);
  }

  /** Straight there, for whoever turned animations off, or before anyone looks. */
  jump() {
    this.aim();
    for (const s of [...this.s, this.page, this.scroll]) s.jump();
    for (const { fade } of this.views.values()) fade.jump();
    this.cover.jump();
    this.second.jump();
    this.slime.jump();
  }

  private target(): Pose {
    const w = this.w;
    const [near, on] = [w.near ?? 0, w.over ? 1 : 0];
    const small = (width: number): number[] => [width + 10 * on, 40, 18, 14];
    const page = (height: number) => [WIDTH, height + 16, 36, 22];
    const all: Record<View, number[]> = {
      rest: [104 + 30 * near + 10 * on, 12 + 8 * near + 4 * on, 7 + 4 * near + 2 * on, 5 + 3 * near],
      song: small(270),
      note: small(this.noted),
      large: [760, 392, 40, 24],
      asks: [WIDTH, 104 + 19 * this.asked, 34, 22],
      rang: [350, 92, 34, 22],
      quick: [WIDTH, w.quick?.answer ? 140 : 64, 28, 22],
      install: [WIDTH, 172, 36, 22],
      music: page(184),
      shelf: page(w.files?.length ? 142 : 102),
    };
    const [width, height, radius, shoulder] = all[w.view];
    return { width, height, radius, shoulder, gap: 0 };
  }

  private aim() {
    const w = this.w;
    const p = this.target();
    const [width, height] = [this.s[0].to, this.s[1].to];
    if (p.width !== width || p.height !== height)
      this.growing = p.width * p.height >= width * height;
    const off = w.view === "song" ? (p.width - 270) / 2 : 0;
    const art =
      w.view === "large" ? [28, 26, 208] : w.view === "music" ? [20, 20, 72] : [8 + off, 6, 28];
    const out = !!w.side;
    const wide = w.side === "next" && w.next ? clamp(measure(w.next.title, "500 14px") + 64, 104, 220) : 96;
    const side = out ? [135 + 26 + wide / 2, wide, 40] : [0, Math.min(96, p.width * 0.7), p.height * 0.8];
    [p.width, p.height, p.radius, p.shoulder, ...art, ...side].forEach(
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
    this.second.show(out);
    this.page.to = PAGE[w.view] ?? this.page.to;
  }

  /** One frame. `dt` in seconds. */
  frame(dt: number) {
    dt = Math.min(dt, 0.05);
    this.aim();
    if (calm()) this.jump();
    else this.time += dt;
    const [bounce, length] = this.growing ? [0.3, 0.42] : [0, 0.294];
    this.s.forEach((s, i) => s.step(dt, bounce, i === 1 ? length * 0.92 : length));
    this.page.step(dt, 0.2, 0.36, 0.002);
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
    const p: Pose = { width: v[0], height: Math.max(0, v[1]), radius: Math.max(0, v[2]), shoulder: v[3], gap: 0 };
    this.pose = p;
    const splash = this.slime.splash(p, 490);
    const bend = (all: Point[]) => (splash ? all.map(splash.at) : all);
    const right = (all: Point[]) => all.map(([x, y]): Point => [x + HALF, y]);
    const main = bend(points(p, 0));
    const q: Pose = {
      width: v[8],
      height: v[9],
      radius: Math.min(20, v[9] * 0.45),
      shoulder: Math.min(14, v[9] * 0.35),
      gap: 0,
    };
    const there = v[7] > 1 && p.height > 1;
    const side = there ? bend(points(q, v[7])) : null;
    const join = there && !splash ? neck(p, 0, q, v[7]) : null;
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
      inside.style.transform = `translateX(${HALF + v[7] - v[8] / 2}px)`;
      inside.style.width = `${v[8]}px`;
      inside.style.opacity = String(this.second.now * (splash?.seen ?? 1));
    }
    const views = this.q(".views");
    views.style.transform = splash ? `scale(${splash.wide}, ${splash.low})` : "";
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
    cover.style.transform = `translate(${HALF - p.width / 2 + v[4]}px, ${v[5]}px)`;
    cover.style.width = cover.style.height = `${v[6]}px`;
    cover.style.borderRadius = `${Math.min(22, v[6] * 0.222)}px`;

    const dots = this.q(".dots");
    dots.style.opacity = this.w.view in PAGE ? "1" : "0";
    dots.style.transform = `translateY(${p.height - 10}px)`;
    const x = (i: number) => (i - (PAGES - 1) / 2) * 13;
    [...dots.children].forEach((e, i) => {
      // the first one is the mark of the page it's on, and the others make room for it
      const [dot, away] = [i - 1, i - 1 - this.page.at];
      const to = i ? x(dot) + 5 * clamp(away, -1, 1) : x(this.page.at);
      const el = e as HTMLElement;
      el.style.transform = `translate(-50%, -50%) translateX(${to}px)`;
      if (i) el.style.opacity = String(Math.min(1, Math.abs(away)));
    });

    const handle = this.q(".handle");
    handle.classList.toggle("out", !!this.w.handle);
    handle.style.transform = `translate(-50%, ${p.height * (splash?.low ?? 1)}px)`;
  }

  private colour(dt: number) {
    const w = this.w;
    const on = (w.song && ["song", "music", "large"].includes(w.view)) || w.view === "install";
    this.seen = calm() ? +!!on : mix(this.seen, on ? 1 : 0, 1 - Math.exp(-dt / 0.16));
    this.palette = w.song && w.view !== "install" ? w.song.palette : OWN;
    const { width, height } = this.pose;
    const canvas = this.q("canvas");
    canvas.style.left = `${HALF - width / 2}px`;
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
    this.el.classList.toggle("shuffled", !!w.shuffle);
    if (w.song) {
      const time = w.at ?? 0;
      this.text("title", w.song.title);
      this.text("artist", w.song.artist);
      this.text("at", clock(time));
      this.text("length", clock(w.song.length));
      this.slid("seek", time / w.song.length);
      this.follow(dt, time);
    }
    this.slid("volume", w.volume ?? 0.5);
    if (w.timer) {
      this.text("left", clock(Math.ceil(w.timer.left)));
      this.text("label", w.timer.label);
      this.rings("timer", w.timer.left / w.timer.total);
    }
    if (w.song) this.q(".cover").style.backgroundImage = w.song.cover;
    // what it was stays while it goes away
    if (w.side) this.q(".side-in").classList.toggle("next", w.side === "next");
    if (w.side === "next" && w.next) {
      this.text("coming", w.next.title);
      this.q(".print").style.backgroundImage = w.next.cover;
      const [a, b] = w.next.palette;
      this.q(".side-in").style.setProperty("--flow", `linear-gradient(100deg, ${css(a)}, ${css(b)})`);
    }
    if (w.view === "quick" && w.quick) {
      const field = this.q<HTMLInputElement>(".typed");
      if (field.value !== w.quick.typed) field.value = w.quick.typed;
      this.text("answer", w.quick.answer);
      this.text("hint", w.quick.hint);
      this.q(".answer").style.opacity = w.quick.answer ? "1" : "0";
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
  }

  private rings(name: string, part: number) {
    for (const r of this.el.querySelectorAll(`[data-ring=${name}] circle:last-child`))
      r.setAttribute("stroke-dasharray", `${clamp(part, 0, 1).toFixed(4)} 2`);
  }

  private slid(name: string, part: number) {
    for (const e of this.el.querySelectorAll<HTMLElement>(`[data-slide=${name}]`))
      e.style.setProperty("--part", clamp(part).toFixed(4));
  }

  private dance(dt: number) {
    for (const e of this.el.querySelectorAll<HTMLElement>("[data-bars]")) {
      if (!e.closest(".in")) continue;
      const n = +e.dataset.bars!;
      const was = this.heights.get(e) ?? Array(n).fill(0.12);
      const t = this.time;
      const now = was.map((h, i) => {
        const beat = Math.exp(-((t * 1.27) % 1) * 3.2) * (1 - i / n);
        const own = Math.abs(Math.sin(t * (2.1 + ((i * 7) % 5) * 0.62) + i * 1.7));
        const made = 0.16 + 0.5 * beat + 0.62 * own * (0.55 + 0.45 * Math.sin(t * 0.9 + i));
        const to = clamp(made, 0.14, 1);
        return mix(h, to, 1 - Math.exp(-dt / (to > h ? 0.045 : 0.13)));
      });
      this.heights.set(e, now);
      now.forEach((h, i) => ((e.children[i] as HTMLElement).style.transform = `scaleY(${h.toFixed(3)})`));
    }
  }

  private sing(song: Song) {
    const box = this.q(".lyrics > div");
    box.innerHTML = song.lines
      .map((l) => `<p>${l.words ? l.words.split(" ").map((w) => `<span>${w}</span>`).join(" ") : "♪"}</p>`)
      .join("");
    this.lyrics = { song, lines: [...box.children] as HTMLElement[], mids: [] };
  }

  /** The words light up as they're sung, and move along. */
  private follow(dt: number, time: number) {
    const w = this.w;
    if (w.view !== "large" || !w.song) return;
    const { lines } = this.lyrics;
    this.text("then", `Next: ${SONGS.find((s) => s !== w.song)!.title}`);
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
    this.scroll.step(dt, 0, 0.6);
    this.q(".lyrics > div").style.transform = `translateY(${-this.scroll.at}px)`;
  }

  private note(n: Note) {
    const key = [n.icon, n.mark, n.text, n.button, n.from, n.link, n.colour, n.ring !== undefined, !!n.end].join("|");
    if (key !== this.keys.note) {
      this.keys.note = key;
      const [text, end] = [measure(n.text, "600 15px"), n.end ? 50 : n.button ? 78 : n.from ? measure(n.from, "600 15px") + 12 : 0];
      const left = n.icon || n.ring !== undefined || n.colour ? 46 : 20;
      this.noted = Math.ceil(left + text + end + 20);
      const sign = n.mark ?? (n.icon
        ? icon(n.icon, n.ring === undefined ? 20 : 16)
        : n.colour
          ? `<b style="background:${n.colour}"></b>`
          : "");
      const el = this.views.get("note")!.el;
      el.style.width = `${this.noted}px`;
      el.style.marginLeft = `${-this.noted / 2}px`;
      el.style.setProperty("--c", n.colour ?? "#fff");
      el.querySelector(".note")!.innerHTML =
        (n.ring === undefined ? "" : ring(24, 20, 12.5, "note")) +
        `<span class="mark a" ${around(24, 20, 11)}>${sign}</span>` +
        `<span class="a" style="left:${left}px;top:0;height:40px;white-space:nowrap" data-t="note"></span>` +
        (n.end ? words("number", "end", at(this.noted - 62, 0, this.noted - 14, 40)) : "") +
        (n.from ? words("from a", "from", at(left + text + 12, 0, this.noted, 40)) : "") +
        (n.button ? button("tint pill", at(this.noted - 80, 7, this.noted - 7, 33), n.button) : "") +
        (n.link ? `<a href="${n.link}" target="_blank" rel="noopener" aria-label="${n.text}, ${n.from}" ${at(0, 0, this.noted, 40)}></a>` : "");
      this.text("note", n.text);
      this.text("from", n.from ?? "");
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
    const key = a.title + a.detail + a.mark;
    if (key === this.keys.ask) return;
    this.keys.ask = key;
    this.asked = Math.ceil(measure(a.detail, "400 14px") / 380);
    this.text("asks", a.title);
    if (a.mark) {
      const who = this.q(".claude");
      who.innerHTML = a.mark;
      who.style.color = a.colour ?? "";
    }
    this.text("detail", a.detail);
    const wide = (400 - 10 * (a.answers.length - 1)) / a.answers.length;
    const top = 104 + 19 * this.asked - 50;
    this.q(".answers").innerHTML = a.answers
      .map((name, i) => {
        const l = 20 + (wide + 10) * i;
        return button(i ? "soft" : "tint", at(l, top, l + wide, top + 36), name);
      })
      .join("");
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
      e.innerHTML = `<span class="look">${f.picture ? "" : icon("pdf", 26)}</span><span class="said"></span>`;
      if (f.picture) (e.firstElementChild as HTMLElement).style.background = f.picture;
      e.children[1].textContent = f.name;
      box.append(e);
    });
  }
}
