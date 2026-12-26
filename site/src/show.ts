// The pictures of the real program, on the screen you've just stepped away from. They sit side by
// side like the desktops of Windows: push them, and they roll on with what you gave them.

import { Spring, calm, clamp, mix, part } from "./motion";

/** How long a push rolls on, and how long a click takes, in seconds. */
const ROLLS = 0.34;
const TURNS = 0.15;

export class Show {
  private tv: HTMLElement;
  private strip: HTMLElement;
  private shots: HTMLElement[];
  private name: HTMLElement;
  private blur = document.querySelector("#rush feGaussianBlur")!;
  private at = new Spring(0);
  private slows = TURNS;
  /** The screen itself gives way a little to a hard push. */
  private shove = new Spring(0);
  private held = false;
  private speed = 0;
  private on = false;
  private wide = 1;
  private rest = 0;

  constructor(private el: HTMLElement) {
    this.tv = el.querySelector(".tv")!;
    this.strip = el.querySelector(".strip")!;
    this.shots = [...el.querySelectorAll("figure")];
    this.name = el.querySelector(".names span")!;
    this.tv.addEventListener("pointerdown", (e) => this.grab(e));
    el.querySelectorAll<HTMLElement>(".names button").forEach((b, i) => (b.onclick = () => this.go(i ? 1 : -1)));
    addEventListener("keydown", (e) => {
      const way = e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : 0;
      if (!this.on || !way || e.ctrlKey || e.altKey || e.metaKey) return;
      e.preventDefault();
      this.go(way);
    });
  }

  /** The pictures only load once someone gets close to them. */
  load() {
    for (const i of this.el.querySelectorAll<HTMLImageElement>("img[data-src]")) {
      i.src = i.dataset.src!;
      i.removeAttribute("data-src");
    }
  }

  private go(way: number) {
    this.to(Math.round(this.at.to) + way);
  }

  private to(n: number) {
    this.at.to = n;
    this.slows = TURNS;
  }

  /** Two fingers sideways on a trackpad, which rolls on by itself. */
  aside(dx: number) {
    if (!this.on) return false;
    this.at.at += dx / this.wide;
    this.at.to = this.at.at;
    this.at.speed = 0;
    this.held = true;
    clearTimeout(this.rest);
    this.rest = setTimeout(() => {
      this.held = false;
      this.to(Math.round(this.at.at));
    }, 90);
    return true;
  }

  private grab(e: PointerEvent) {
    if (!this.on || e.button || (e.target as Element).closest("button")) return;
    const id = e.pointerId;
    const from = Math.round(this.at.at);
    let [x, time] = [e.clientX, e.timeStamp];
    this.held = true;
    this.speed = 0;
    this.at.speed = 0;
    this.at.to = this.at.at;
    this.tv.classList.add("held");
    const move = (e: PointerEvent) => {
      if (e.pointerId !== id) return;
      const by = (x - e.clientX) / this.wide;
      const dt = Math.max(1, e.timeStamp - time) / 1000;
      this.at.at += by;
      this.at.to = this.at.at;
      this.speed = mix(this.speed, by / dt, 1 - Math.exp(-dt / 0.04));
      [x, time] = [e.clientX, e.timeStamp];
    };
    const up = (e: PointerEvent) => {
      if (e.pointerId !== id) return;
      removeEventListener("pointermove", move);
      removeEventListener("pointerup", up);
      removeEventListener("pointercancel", up);
      this.held = false;
      this.tv.classList.remove("held");
      // held still before letting go
      const speed = e.timeStamp - time > 90 ? 0 : clamp(this.speed, -12, 12);
      this.speed = 0;
      this.at.speed = speed;
      this.slows = ROLLS;
      this.at.to = Math.round(this.at.at + speed * ROLLS);
      // a short flick is enough for the next one
      if (this.at.to === from && Math.abs(speed) > 0.5) this.at.to = from + Math.sign(speed);
    };
    addEventListener("pointermove", move);
    addEventListener("pointerup", up);
    addEventListener("pointercancel", up);
  }

  /** How many pictures to the right of the one in front this is, the short way round. */
  private off(i: number) {
    const n = this.shots.length;
    return ((((i - this.at.at + n / 2) % n) + n) % n) - n / 2;
  }

  /** `near` is how far the camera is on its way there, from 0 to 1. */
  frame(dt: number, on: boolean, near: number, w: number, h: number) {
    if (on !== this.on) {
      this.on = on;
      this.el.inert = !on;
    }
    this.el.hidden = near < 0.05;
    if (this.el.hidden) return;

    if (calm()) this.at.jump();
    // this exact period is what rolling to a stop looks like
    if (!this.held) this.at.step(dt, 0, Math.PI * 2 * this.slows, 0.0006);
    const speed = calm() ? 0 : this.held ? this.speed : this.at.speed;
    this.shove.to = clamp(-speed * 5, -26, 26);
    this.shove.step(dt, 0.35, 0.5, 0.02);

    const wide = Math.min(w * (w < 860 ? 0.92 : 0.6), h * 0.88);
    this.wide = wide;
    this.el.style.setProperty("--wide", `${wide}px`);
    this.el.style.opacity = String(part(near, 0.2, 0.6));
    this.tv.style.transform = `translateX(${this.shove.at}px) scale(${mix(1.5, 1, near)})`;

    const rush = Math.min(16, Math.abs(speed) * wide * 0.0028);
    this.strip.style.filter = rush > 0.7 ? "url(#rush)" : "";
    if (rush > 0.7) this.blur.setAttribute("stdDeviation", `${rush.toFixed(1)} 0`);

    let front = 0;
    this.shots.forEach((e, i) => {
      const off = this.off(i);
      if (Math.abs(off) < Math.abs(this.off(front))) front = i;
      const seen = Math.abs(off) < 1.05;
      e.style.visibility = seen ? "" : "hidden";
      if (!seen) return;
      e.style.transform = `translateX(${off * 103}%)`;
      // what's in the picture lags behind it a little
      (e.firstElementChild as HTMLElement).style.transform = `translateX(${-off * 16}%)`;
    });
    const name = this.shots[front].dataset.name!;
    if (this.name.textContent !== name) this.name.textContent = name;
  }
}
