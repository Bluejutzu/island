// The name at the very bottom. It fills up with the colours of a song as you scroll, and its
// `and` climbs, each letter a step higher than the one before.

import { css, type Colour } from "./flow";
import { Spring, calm, clamp, mix, part, smooth } from "./motion";
import { OWN, SONGS } from "./songs";

// without the darkest of each, which would be lost on black
export const SETS = [OWN, ...SONGS.map((s) => s.palette)].map((p) => p.slice(0, 3));
/** Seconds each set of colours stays. */
const STAYS = 5;
/** How many steps each letter climbs. */
const CLIMBS = [0, 0, 0, 1, 2, 3];

/** Pixels a letter is high when its shape is looked at. */
const FINE = 120;

/** What of its box a letter fills: whether a point, as parts of the box, is on it or in one of its holes. */
function shape(el: HTMLElement) {
  const { fontWeight, fontFamily, fontSize, paddingLeft } = getComputedStyle(el);
  const k = FINE / el.offsetHeight;
  const [w, h] = [Math.ceil(el.offsetWidth * k), FINE];
  const ctx = Object.assign(document.createElement("canvas"), { width: w, height: h }).getContext("2d", { willReadFrequently: true })!;
  ctx.font = `${fontWeight} ${parseFloat(fontSize) * k}px ${fontFamily}`;
  const { fontBoundingBoxAscent: up, fontBoundingBoxDescent: down } = ctx.measureText(el.textContent!);
  ctx.fillText(el.textContent!, parseFloat(paddingLeft) * k, (h - up - down) / 2 + up);
  const { data } = ctx.getImageData(0, 0, w, h);
  const ink = (x: number, y: number) => data[(y * w + x) * 4 + 3] > 90;
  return (u: number, v: number) => {
    const [x, y] = [Math.floor(u * w), Math.floor(v * h)];
    if (x < 0 || y < 0 || x >= w || y >= h) return false;
    const some = (n: number, on: (i: number) => boolean) => Array.from({ length: Math.max(0, n) }, (_, i) => i).some(on);
    const across = some(x + 1, (i) => ink(i, y)) && some(w - x, (i) => ink(x + i, y));
    return across && some(y + 1, (i) => ink(x, i)) && some(h - y, (i) => ink(x, y + i));
  };
}

export class Footer {
  /** `held` is by one of the others, and `mine` is where you took it. */
  readonly letters: { el: HTMLElement; up: Spring; side: Spring; fill: Spring; held: boolean; mine: { x: number; y: number } | null }[];
  private pointer = { x: -9999, y: -9999 };
  private time = 0;
  /** While it's being made: how full the letters are, and which ones are on their step. */
  making: { fill: number; climbs: Set<number> } | null = null;

  constructor(private el: HTMLElement) {
    const word = el.textContent!.trim();
    el.setAttribute("aria-label", word);
    el.innerHTML = [...word].map((c) => `<span aria-hidden="true">${c}</span>`).join("");
    this.letters = [...el.children].map((e) => ({
      el: e as HTMLElement,
      up: new Spring(0),
      side: new Spring(0),
      fill: new Spring(0),
      held: false,
      mine: null,
    }));
    addEventListener("pointermove", (e) => {
      if (e.pointerType === "mouse") this.pointer = { x: e.clientX, y: e.clientY };
    });
  }

  /** Goes on with one of the sets of colours. */
  colours(set: number) {
    this.time = set * STAYS;
  }

  private shapes: { size: number; on: ReturnType<typeof shape>[] } = { size: 0, on: [] };

  /** The letter at a place in the window, or -1. The air around it doesn't count. */
  at(x: number, y: number) {
    const size = this.letters[0].el.offsetHeight;
    if (size !== this.shapes.size) this.shapes = { size, on: this.letters.map((l) => shape(l.el)) };
    return this.letters.findIndex(({ el }, i) => {
      const r = el.getBoundingClientRect();
      return this.shapes.on[i]((x - r.left) / r.width, (y - r.top) / r.height);
    });
  }

  /** You take a letter, and it goes where you go. */
  grab(letter: number, x: number, y: number) {
    const l = this.letters[letter];
    this.pointer = { x, y };
    l.mine = { x: x - l.side.at, y: y + scrollY + l.up.at };
    l.el.classList.add("mine");
  }

  drop() {
    for (const l of this.letters) {
      l.mine = null;
      l.el.classList.remove("mine");
    }
  }

  frame(dt: number) {
    const { making } = this;
    // all of it is lit then, whatever you do
    const still = calm();
    if (!still) this.time += dt;
    const box = this.el.getBoundingClientRect();
    const end = document.documentElement.scrollHeight - innerHeight;
    // from when the name comes into sight until there's nothing left to scroll
    const from = end - Math.min(box.height * 1.25, innerHeight * 0.8);
    const p = still ? 1 : part(scrollY, from, end - 2);
    const step = box.height * 0.085;
    const n = this.letters.length;
    const set = this.time / STAYS;
    const [a, b] = [SETS[Math.floor(set) % SETS.length], SETS[(Math.floor(set) + 1) % SETS.length]];
    const turn = part(set % 1, 0.8, 1);
    const colours = a.map((c, i) => c.map((v, k) => mix(v, b[i][k], turn)) as Colour);

    this.letters.forEach(({ el, up, side, fill, held, mine: taken }, i) => {
      const mid = box.left + el.offsetLeft + el.offsetWidth / 2;
      const by = Math.hypot(this.pointer.x - mid, (this.pointer.y - box.top - box.height / 2) * 0.8);
      const near = still || making ? 0 : clamp(1 - by / (box.height * 0.8)) ** 2;
      // each one waits for the one before
      const mine = part(p, (i / n) * 0.45, 0.55 + (i / n) * 0.45);
      // the first ones stay down, unless someone lifts them
      const lift = CLIMBS[i] ? Math.max(near, +held) : held ? 1.8 : 0;
      up.to = step * (CLIMBS[i] * (making ? +making.climbs.has(i) : mine) + lift);
      fill.to = making ? making.fill : Math.max(mine, near);
      if (taken) up.to = taken.y - this.pointer.y - scrollY;
      side.to = taken ? this.pointer.x - taken.x : 0;
      if (still) up.jump(), side.jump(), fill.jump();
      up.step(dt, taken ? 0 : 0.35, taken ? 0.14 : 0.5);
      side.step(dt, taken ? 0 : 0.35, taken ? 0.14 : 0.5);
      fill.step(dt, 0, 0.45, 0.001);
      el.style.transform = `translate(${side.at.toFixed(2)}px, ${-up.at.toFixed(2)}px)`;
      el.style.setProperty("--fill", `${(fill.at * 116 - 8).toFixed(1)}%`);
      // the same colours flow through all of them, a little further along in each
      const at = this.time * 0.12 + i / n;
      const pick = (o: number) => {
        const s = ((at + o) % 1) * 3;
        const [c, d] = [colours[Math.floor(s)], colours[(Math.floor(s) + 1) % 3]];
        const mixed = c.map((v, k) => mix(v, d[k], smooth(0.2, 0.8, s % 1)));
        // halfway between two colours is grey, so it gets some of its colour back
        const grey = (mixed[0] + mixed[1] + mixed[2]) / 3;
        return css(mixed.map((v) => clamp(grey + (v - grey) * 1.35)) as Colour);
      };
      el.style.setProperty("--from", pick(0));
      el.style.setProperty("--to", pick(0.3));
    });
  }
}
