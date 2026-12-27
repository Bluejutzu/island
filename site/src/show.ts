// The pictures of the real program. Step back from the one screen, and it was one of many: they hang
// on a wall that curves around you. Pick one to come closer.

import { Spring, calm, clamp, fade, mix, part } from "./motion";

interface Screen {
  el: HTMLButtonElement;
  img: HTMLImageElement;
  /** How much wider than high. */
  shape: number;
  /** Where its middle is along the wall, and how large it is there. */
  x: number;
  y: number;
  wide: number;
  /** How far from the middle of the wall, from 0 to 1. The ones further out come on later. */
  out: number;
  open: Spring;
  lift: Spring;
}

const GAP = 0.014;

export class Show {
  private all: Screen[];
  private wall: HTMLElement;
  private shown: HTMLElement;
  private open: Screen | null = null;
  private over: Screen | null = null;
  private lean = { x: new Spring(0), y: new Spring(0) };
  private on = false;
  private size = "";
  private wide = 1;

  constructor(private el: HTMLElement) {
    this.wall = el.querySelector(".screens")!;
    this.shown = el.querySelector(".shown")!;
    this.all = [...el.querySelectorAll("button")].map((el) => {
      const img = el.querySelector("img")!;
      const s = { el, img, shape: img.width / img.height, x: 0, y: 0, wide: 0, out: 0, open: new Spring(0), lift: new Spring(0) };
      el.addEventListener("pointerenter", (e) => e.pointerType === "mouse" && (this.over = s));
      el.addEventListener("pointerleave", () => (this.over = null));
      return s;
    });
    el.addEventListener("click", (e) => {
      const hit = this.all.find((s) => s.el.contains(e.target as Element)) ?? null;
      this.pick(hit === this.open ? null : hit);
    });
    addEventListener("pointermove", (e) => {
      if (e.pointerType !== "mouse") return;
      this.lean.x.to = e.clientX / innerWidth - 0.5;
      this.lean.y.to = e.clientY / innerHeight - 0.5;
    });
    addEventListener("keydown", (e) => {
      if (!this.on || !this.open || e.ctrlKey || e.altKey || e.metaKey) return;
      const way = e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : 0;
      if (!way && e.key !== "Escape") return;
      e.preventDefault();
      const there = this.there;
      const next = way ? there[(there.indexOf(this.open) + way + there.length) % there.length] : null;
      next?.el.focus({ preventScroll: true });
      this.pick(next);
    });
  }

  /** The pictures only load once someone gets close to them. */
  load() {
    for (const { img } of this.all) {
      if (!img.dataset.src) continue;
      img.src = img.dataset.src;
      void img.decode().catch(() => {});
      img.removeAttribute("data-src");
    }
  }

  private get there() {
    return this.all.filter((s) => !s.el.hidden);
  }

  private pick(s: Screen | null) {
    if (s === this.open) return;
    this.open = s;
    this.all.forEach((o) => {
      o.open.to = +(o === s);
      o.el.ariaExpanded = String(o === s);
    });
    this.el.parentElement!.classList.toggle("closer", !!s);
    if (s) this.shown.innerHTML = `<b>${s.el.textContent!.trim()}</b>${s.img.alt}`;
    if (s && calm()) fade(s.el);
  }

  /** Rows of the same width, each as high as its pictures need. */
  private hang(w: number, h: number) {
    const few = w < 860 && h > w;
    this.all.forEach((s) => (s.el.hidden = few && "extra" in s.el.dataset));
    const [there, across] = [this.there, few ? 2 : 4];
    const rows = Array.from({ length: there.length / across }, (_, i) => there.slice(i * across, (i + 1) * across));
    // for a wall that's 1 wide
    const gap = few ? 0.035 : GAP;
    const high = rows.map((r) => (1 - gap * (across - 1)) / r.reduce((sum, s) => sum + s.shape, 0));
    const total = high.reduce((sum, v) => sum + v + gap, -gap);
    const wide = (this.wide = Math.min(w * (few ? 0.9 : 0.84), Math.min(h * (few ? 0.62 : 0.6), h - 190) / total));
    let y = -total / 2;
    rows.forEach((row, i) => {
      let x = -0.5;
      for (const s of row) {
        s.wide = high[i] * s.shape * wide;
        s.x = x * wide + s.wide / 2;
        s.y = (y + high[i] / 2) * wide;
        s.out = clamp(Math.hypot(s.x, s.y) / (wide * 0.5));
        x += high[i] * s.shape + gap;
      }
      y += high[i] + gap;
    });
  }

  /** `near` is how far the camera is on its way there, from 0 to 1. */
  frame(dt: number, on: boolean, near: number, w: number, h: number) {
    if (on !== this.on) {
      this.on = on;
      this.el.inert = !on;
      if (!on) this.pick(null);
    }
    this.el.hidden = near < 0.02;
    if (this.el.hidden) return;
    if (this.size !== `${w} ${h}`) {
      this.size = `${w} ${h}`;
      this.hang(w, h);
    }

    const still = calm();
    const far = w < 860 ? w * 2.4 : w;
    this.el.style.perspective = `${far}px`;
    this.el.style.setProperty("--named", String(part(near, 0.85, 1)));
    // the wall is part of a circle, and you stand inside of it
    const round = this.wide * (w < 860 ? 2 : 0.9);
    const front = round * (1 - Math.cos((this.wide * 0.5) / round)) + 40;
    const closer = clamp(Math.max(...this.all.map((s) => s.open.at)));

    for (const [k, to] of [["x", this.lean.x.to], ["y", this.lean.y.to]] as const) {
      const s = this.lean[k];
      const want = still || this.open || !on ? 0 : to;
      s.to = want;
      if (still) s.jump();
      s.step(dt, 0, 1.1, 0.0005);
      s.to = to;
    }
    this.wall.style.transform =
      `translateZ(${(1 - near) * far * 0.6}px) rotateX(${-this.lean.y.at * 5}deg) rotateY(${this.lean.x.at * 7}deg)`;

    for (const s of this.all) {
      s.lift.to = +(s === this.over && !this.open && !still);
      if (still) [s.open, s.lift].forEach((v) => v.jump());
      s.open.step(dt, 0.12, 0.62, 0.0005);
      s.lift.step(dt, 0.25, 0.4, 0.002);
      const o = s.open.at;
      // what's in front is nearer, so it's made as much smaller
      const nearer = 1 - front / far;
      const full = Math.min(w * (w < 860 ? 0.93 : 0.82), Math.min(h * 0.68, h - 170) * s.shape) * nearer;
      const wide = mix(s.wide, full, o);
      const turn = s.x / round;
      const x = mix(round * Math.sin(turn), 0, o);
      const z = mix(round * (1 - Math.cos(turn)) + s.lift.at * 36 - closer * 170, front, o);
      const { style } = s.el;
      style.width = `${wide}px`;
      style.height = `${wide / s.shape}px`;
      style.setProperty("--by", `${wide / 100}px`);
      style.transform = `translate(-50%, -50%) translate3d(${x}px, ${mix(s.y, 0, o)}px, ${z}px) rotateY(${mix(-turn, 0, o)}rad)`;
      // first there's a dark screen, then it comes on
      style.opacity = String(part(near, 0.12, 0.4));
      s.img.style.opacity = String(part(near, 0.3 + 0.45 * s.out, 0.5 + 0.48 * s.out) * mix(1 - 0.72 * closer, 1, clamp(o)));
    }
  }
}
