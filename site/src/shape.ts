// The outline, the drop between two islands, and what a throw does to them. From
// ../../src/shape/outline.rs and slime.rs.

import { Spring, clamp, mix } from "./motion";

export interface Pose {
  width: number;
  height: number;
  /** Bottom corners. */
  radius: number;
  /** Above 0 the top corners curve out into the edge, below 0 they're round. */
  shoulder: number;
  gap: number;
}

export type Point = [number, number];

const ROUND = 0.5522848;

/** The shape around `x`, as points close enough together to be bent. */
export function points(p: Pose, x: number): Point[] {
  const w = Math.max(4, p.width);
  const h = Math.max(0.01, p.height);
  const [left, right, top, bottom] = [x - w / 2, x + w / 2, p.gap, p.gap + h];
  const edge = p.shoulder >= 0;
  let r = clamp(p.radius, 0, Math.min(w / 2, h));
  const s = edge ? Math.min(p.shoulder, h - r) : Math.min(-p.shoulder, w / 2, h / 2);
  if (!edge) r = Math.min(r, h - s);
  const out = edge ? s : -s;
  const all: Point[] = [[left - out, top]];
  const line = (to: Point) => {
    const from = all[all.length - 1];
    const n = clamp(Math.ceil(Math.hypot(to[0] - from[0], to[1] - from[1]) / 6), 1, 200);
    for (let i = 1; i <= n; i++) all.push([mix(from[0], to[0], i / n), mix(from[1], to[1], i / n)]);
  };
  const arc = (to: Point, sideways: boolean) => {
    const from = all[all.length - 1];
    const [dx, dy] = [to[0] - from[0], to[1] - from[1]];
    const a: Point = sideways ? [from[0] + dx * ROUND, from[1]] : [from[0], from[1] + dy * ROUND];
    const b: Point = sideways ? [to[0], to[1] - dy * ROUND] : [to[0] - dx * ROUND, to[1]];
    const n = clamp(Math.ceil(Math.hypot(dx, dy) / 2.4), 1, 24);
    for (let i = 1; i <= n; i++) {
      const t = i / n;
      const u = 1 - t;
      const at = (k: 0 | 1) =>
        u * u * u * from[k] + 3 * u * u * t * a[k] + 3 * u * t * t * b[k] + t * t * t * to[k];
      all.push([at(0), at(1)]);
    }
  };
  arc([left, top + s], true);
  line([left, bottom - r]);
  arc([left + r, bottom], false);
  line([right - r, bottom]);
  arc([right, bottom - r], true);
  line([right, top + s]);
  arc([right + out, top], false);
  return all;
}

/** What still joins two islands just after they split, or nothing. */
export function neck(a: Pose, ax: number, b: Pose, bx: number): Point[] | null {
  const corner = (p: Pose, x: number) => {
    const radius = Math.max(0, Math.min(p.radius, p.height, p.width / 2));
    return { x, y: p.gap + p.height - radius, radius };
  };
  const [c, d] = [corner(a, ax), corner(b, bx)];
  const gap = bx - b.width / 2 - (ax + a.width / 2);
  const low = Math.min(a.height, b.height);
  // the dent gets deeper the further they're apart, until it's all the way through
  const dent = 3 + (gap / 15) * low;
  if (gap < -c.radius || dent <= 0.5 || dent > low - 3) return null;
  c.x += a.width / 2 - c.radius;
  d.x -= b.width / 2 - d.radius;
  const apart = (d.x - c.x) / 2;
  if (apart <= 0) return null;
  const r = (c.radius + d.radius) / 2;
  const q = (apart * apart - 2 * r * dent + dent * dent) / (2 * dent);
  const [ta, tb] = [c.radius + q, d.radius + q];
  const [dx, dy] = [d.x - c.x, d.y - c.y];
  const far = Math.hypot(dx, dy);
  const along = (ta * ta - tb * tb + far * far) / (2 * far);
  const out = Math.sqrt(ta * ta - along * along);
  if (!(q > 0.5) || !(out > 0)) return null;
  const [mx, my] = [c.x + (dx * along - dy * out) / far, c.y + (dy * along + dx * out) / far];
  const touch = (k: typeof c, to: number): Point => [
    k.x + ((mx - k.x) * k.radius) / to,
    k.y + ((my - k.y) * k.radius) / to,
  ];
  const [from, to] = [touch(c, ta), touch(d, tb)];
  const [s, e] = [Math.atan2(from[1] - my, from[0] - mx), Math.atan2(to[1] - my, to[0] - mx)];
  const all: Point[] = [];
  for (let i = 0; i <= 14; i++) {
    const g = mix(s, e, i / 14);
    all.push([mx + q * Math.cos(g), my + q * Math.sin(g)]);
  }
  all.push([to[0], a.gap], [from[0], a.gap]);
  return all;
}

export const path = (all: Point[]) =>
  "M" + all.map(([x, y]) => `${x.toFixed(2)} ${y.toFixed(2)}`).join("L") + "Z";

/** Thrown at the edge it splats like slime, soaks away, and seeps back in. */
export class Slime {
  private way: "whole" | "held" | "off" | "back" = "whole";
  private flat = new Spring(0);
  private gone = 0;
  private seed = 1;
  private force = 0;

  hold(push: number) {
    this.way = "held";
    this.gone = 0;
    this.flat.to = 17 * (1 - Math.exp(-1.6 * Math.abs(push))) * (push < 0 ? -0.8 : 1);
  }

  letGo() {
    if (this.way !== "held") return;
    this.way = "whole";
    this.flat.to = 0;
  }

  splat(force: number) {
    this.way = "off";
    this.seed = Math.random() * 6;
    this.force = clamp(force);
    this.flat.to = 100;
    this.flat.speed = Math.max(this.flat.speed, 900 * this.force);
  }

  back() {
    if (this.way === "off") this.way = "back";
  }

  get off() {
    return this.way === "off";
  }

  get moving() {
    if (this.way === "off") return this.gone < 1;
    return this.way === "back" || this.flat.moving;
  }

  jump() {
    if (this.way === "off") this.gone = 1;
    else {
      this.way = "whole";
      this.gone = this.flat.to = 0;
      this.flat.jump();
    }
  }

  step(dt: number) {
    const f = this.flat;
    if (this.way === "whole") f.step(dt, 0.55, 0.36);
    else if (this.way === "held") f.step(dt, 0, 0.09);
    else if (this.way === "off") {
      f.step(dt, 0, mix(0.7, 0.13, this.force));
      if (f.at > 80) this.gone = Math.min(1, this.gone + dt / mix(0.75, 0.2, this.force));
    } else {
      this.gone = Math.max(0, this.gone - dt / 0.34);
      if (this.gone < 0.45) {
        f.to = 0;
        f.step(dt, 0.42, 0.44);
        if (this.gone === 0 && !f.moving) this.way = "whole";
      }
    }
  }

  /** Where each point goes, or nothing while it's whole. */
  splash(p: Pose, room: number) {
    const flat = this.flat.at / 100;
    if (flat === 0 && this.gone === 0) return null;
    const half = p.width / 2 + Math.max(0, p.shoulder);
    const most = clamp(room / (half * 1.43), 1, mix(1.7, 2.3, this.force));
    const wide =
      (flat < 0 ? 1 + 0.5 * flat : 1 + (most - 1) * flat) * (1 + 0.1 * this.gone);
    const low = Math.max(0.12, 1 - 0.8 * flat);
    const high = p.gap + p.height;
    const f = clamp(flat);
    const rise = p.gap * clamp(flat * 5);
    return {
      wide,
      low,
      seen: this.gone > 0 ? 0 : 1 - clamp((flat - 0.25) / 0.45),
      at: ([x, y0]: Point): Point => {
        const y = Math.max(0, y0 - rise);
        const up = 1 - clamp(y / high);
        const out = x * wide * (1 + 0.3 * f * up ** 3);
        const side = clamp(x / half, -1.5, 1.5);
        const wave = (by: number, from: number) => Math.sin(out / by + this.seed * from);
        const lumps = 0.6 * wave(43, 1) + 0.4 * wave(24, 2.3);
        const dome = Math.max(0, 1 - f * 0.5 * side * side);
        const down = y * low * dome * (1 + mix(0.2, 0.55, this.force) * f * lumps);
        const drop = ((wave(35, 1.7) + 1) / 2) ** 3;
        const gone = Math.min(1, this.gone * (1 + 0.4 * side * side));
        return [out, down * (1 - gone ** (1.1 + 1.9 * drop))];
      },
    };
  }
}
