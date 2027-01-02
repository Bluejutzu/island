// The island's own springs and curves, from ../../src/shape/motion.rs and ease.rs.

const TAU = Math.PI * 2;

export const clamp = (v: number, low = 0, high = 1) => Math.min(high, Math.max(low, v));
/** Any number in between. */
export const some = (a: number, b: number) => a + Math.random() * (b - a);
export const mix = (a: number, b: number, part: number) => a + (b - a) * part;
/** How far `v` is on its way from `a` to `b`, from 0 to 1. */
export const part = (v: number, a: number, b: number) => clamp((v - a) / (b - a));
export const smooth = (a: number, b: number, v: number) => {
  const t = part(v, a, b);
  return t * t * (3 - 2 * t);
};

const asked = matchMedia("(prefers-reduced-motion: reduce)");
/** Whether someone would rather not see things move. Then they fade instead. */
export const calm = () => asked.matches;
export const fade = (el: Element) => void el.animate({ opacity: [0, 1] }, { duration: 350, easing: "ease-out" });

type Curve = [number, number, number, number];
export const EMPH: Curve = [0.2, 0, 0, 1];
export const DECEL: Curve = [0.05, 0.7, 0.1, 1];
export const ACCEL: Curve = [0.3, 0, 0.8, 0.15];

/** A CSS `cubic-bezier`: how far along at `t`. */
export function ease([x1, y1, x2, y2]: Curve, t: number) {
  if (t <= 0 || t >= 1) return clamp(t);
  const at = (a: number, b: number, s: number) => {
    const u = 1 - s;
    return 3 * u * u * s * a + 3 * u * s * s * b + s * s * s;
  };
  let low = 0;
  let high = 1;
  for (let i = 0; i < 16; i++) {
    const s = (low + high) / 2;
    if (at(x1, x2, s) < t) low = s;
    else high = s;
  }
  return at(y1, y2, (low + high) / 2);
}

export class Spring {
  speed = 0;
  to: number;
  constructor(public at: number) {
    this.to = at;
  }

  get moving() {
    return this.at !== this.to || this.speed !== 0;
  }

  /** `bounce` 0 never overshoots, `length` is the natural period in seconds. */
  step(dt: number, bounce: number, length: number, rest = 0.05) {
    const omega = TAU / length;
    const damping = 2 * (1 - bounce) * omega;
    for (let left = dt; left > 0; left -= 1 / 480) {
      const h = Math.min(left, 1 / 480);
      this.speed += (omega * omega * (this.to - this.at) - damping * this.speed) * h;
      this.at += this.speed * h;
    }
    if (Math.abs(this.to - this.at) < rest && Math.abs(this.speed) < rest * 10) this.jump();
  }

  jump() {
    this.at = this.to;
    this.speed = 0;
  }
}

/** Arrives softly just after the shape starts to grow, and leaves quickly. */
export class Fade {
  shown = false;
  private from = 0;
  private time = 1;

  show(shown: boolean) {
    if (shown === this.shown) return;
    this.from = this.now;
    this.shown = shown;
    this.time = 0;
  }

  step(dt: number) {
    this.time = Math.min(1, this.time + dt);
  }

  jump() {
    this.time = 1;
  }

  get now() {
    return this.shown
      ? this.from + (1 - this.from) * ease(DECEL, (this.time - 0.06) / 0.5)
      : this.from * (1 - ease(ACCEL, this.time / 0.18));
  }
}
