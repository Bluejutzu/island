// Cursors like the one in the tour, as if others were here too. They come in from the sides to press
// the install button, and further down they make the footer, see making.ts, and play with the
// letters of the name. Yours turns blue there.

import type { Footer } from "./footer";
import { Look, usual, type Kind } from "./look";
import { Making } from "./making";
import { Spring, calm, clamp, mix, some } from "./motion";

/** The tour's own. */
const BLUE = "#2163f2";
const PASTELS = ["#ffb0c8", "#a8e6b8", "#cbb8ff", "#ffcf9e", "#9fdcf5", "#fbe894", "#f4b5ee", "#ffb3a3"];
/** How close to the button yours starts to point at it. */
const NEAR = 340;
/** How fast the others are at each place. */
const PACES = { away: 1, install: 0.6, name: 0.5 };
/** While they make the footer, and at most, when you keep scrolling at the very bottom. */
const MAKES = 1.85;
const RUSH = 4;
/** How much room they like around them. */
const ROOM = 110;

/** Seconds until someone starts: most of them soon, and a few much later. */
const late = (a: number, b: number) => a + Math.random() ** 1.6 * (b - a);
const shuffled = <T>(all: T[]) => all.map((v) => [Math.random(), v] as const).sort((a, b) => a[0] - b[0]).map(([, v]) => v);
const middle = (r: DOMRect) => ({ x: r.left + r.width / 2, y: r.top + r.height / 2 });

/** The short way round. */
const turn = (s: Spring, want: number) => {
  const left = want - s.at;
  s.to = s.at + Math.atan2(Math.sin(left), Math.cos(left));
};

export interface Point {
  x: number;
  y: number;
}

export interface Step {
  to: () => Point;
  /** What its tip points at once it's there. */
  at?: () => Point;
  /** Seconds it stays there. */
  stays: number;
  /** From how close it counts as there. */
  within?: number;
  presses?: boolean;
  /** Pressed on the way there, too. */
  holds?: boolean;
  /** At work: straight, steady, and not to be pushed around. */
  busy?: boolean;
  /** What it turns into for that. */
  as?: Kind;
  /** Seconds the way takes, if it's not as long as usual. */
  pace?: number;
  /** Every frame, with the seconds since it got there. */
  each?: (there: number) => void;
  /** Which letter it lifts. */
  letter?: number;
}

type Where = "away" | "install" | "name";

/** Where each letter is taken, as a part of its box: the first ones from above, the others from below. */
const GRIPS = [
  [0.5, 0.14],
  [0.5, 0.27],
  [0.35, 0.09],
  [0.42, 0.79],
  [0.24, 0.79],
  [0.4, 0.8],
];

export class Other {
  readonly x = new Spring(0);
  readonly y = new Spring(0);
  readonly el = document.createElement("div");
  private turn = new Spring(0);
  private look: Look;
  private ring: HTMLElement;
  private script!: Generator<Step, void>;
  private step!: Step;
  private where: Where = "away";
  /** What it put onto the page. */
  readonly things: HTMLElement[] = [];
  private there = false;
  private longer = 1;
  private time = 0;
  private age = some(0, 9);
  // all of these are different every time it comes
  /** Seconds a way takes it, as nobody is as quick as the next one. */
  private pace = 1.4;
  /** From 0, who goes right up to things, to 1, who keeps away. */
  private shy = 0.5;
  private side: number;

  constructor(readonly colour: string, private crowd: Crowd, private seat: number) {
    this.el.innerHTML = `<b style="color:${colour}"></b>`;
    this.look = new Look(this.el, colour);
    this.ring = this.el.querySelector("b")!;
    this.side = seat % 2 ? 1 : -1;
    this.y.at = innerHeight * some(0.2, 0.9);
    this.x.at = this.side < 0 ? -60 : innerWidth + 60;
    this.turn.at = this.side < 0 ? 0 : Math.PI;
    this.go("away", seat);
    this.draw(0);
  }

  private gone(stays: number): Step {
    const y = some(0.25, 0.95);
    const to = () => ({ x: this.side < 0 ? -60 : innerWidth + 60, y: innerHeight * y });
    // nobody out there pushes it back in
    return { to, at: () => middle(this.crowd.button), stays, busy: true };
  }

  /** Somewhere around the button, each in its own direction. `far` 0 is on its rim. */
  private around(far: () => number) {
    const apart = Math.ceil(this.crowd.many / 2);
    const angle = clamp(((Math.floor(this.seat / 2) + some(-0.3, 1.3)) / apart) * 1.75 - 0.2, -0.3, 1.5);
    const [c, s] = [Math.cos(angle) * this.side, Math.sin(angle)];
    return {
      to: () => {
        const { button: b } = this.crowd;
        const m = middle(b);
        const f = far();
        return {
          x: clamp(m.x + c * (b.width / 2 - 8 + f * innerWidth * 0.24), 30, innerWidth - 30),
          // above the words down there
          y: Math.min(m.y + s * (b.height / 2 - 6 + f * innerHeight * 0.32), this.crowd.words - 44),
        };
      },
      // the button is wide, so its middle would be too flat an angle from the sides
      at: () => {
        const m = middle(this.crowd.button);
        return { x: mix(m.x, this.x.at, 0.45), y: m.y };
      },
    };
  }

  /** How far away it waits this time. */
  private get far() {
    return clamp(0.3 + this.shy * 0.5 + some(-0.12, 0.2));
  }

  /** Leaves what it was doing and does what's to do there. */
  go(where: Where, seat: number) {
    this.where = where;
    this.seat = seat;
    const part = this.x.at / innerWidth;
    this.side = part < 0.1 ? -1 : part > 0.9 ? 1 : where === "away" ? (part < 0.5 ? -1 : 1) : seat % 2 ? 1 : -1;
    [this.pace, this.shy] = [some(0.95, 1.8), Math.random()];
    this.quit(true);
  }

  quit(waits = false) {
    this.idle = undefined;
    this.letGo();
    this.script?.return();
    this.script = this.does(waits);
    this.next();
  }

  private next() {
    this.letGo();
    this.there = false;
    this.time = 0;
    // none of them ever ends
    this.step = this.script.next().value!;
    const to = this.step.to();
    const far = Math.hypot(to.x - this.x.at, to.y - this.y.at);
    // a long way takes longer, or it looks like a jump
    const goes = this.where === "name" && this.step.within !== Infinity;
    this.longer = goes ? 1 + clamp((far - 150) / 500, 0, 2) * (this.step.holds ? 0.5 : 1) : 1;
  }

  private letGo() {
    const { letter } = this;
    if (letter !== undefined && this.there) this.crowd.footer.letters[letter].held = false;
  }

  private does(waits: boolean) {
    if (this.where === "install") return this.installs(waits ? late(0, 2.2) : 0);
    return this.where === "name" ? this.plays(waits ? late(0, 1.5) : 0) : this.leaves();
  }

  /** Nowhere in particular: a hop somewhere, or a little loop on the way. */
  private roams(): Step {
    const { x, y } = this.crowd.roomy(this, () => ({ x: innerWidth * some(0.07, 0.93), y: innerHeight * some(0.28, 0.9) }));
    const spot = () => ({ x, y });
    const you = Math.random() < 0.6;
    const [gx, gy] = [Math.random(), Math.random()];
    const at = () => (you && this.crowd.pointer) || { x: innerWidth * gx, y: innerHeight * gy };
    if (Math.random() < 0.6) return { to: spot, at, within: 50, stays: some(0.1, 1) };
    const [r, way] = [some(26, 54), Math.random() < 0.5 ? 6 : -6];
    const loop = () => ({ x: spot().x + Math.cos(this.age * way) * r, y: spot().y + Math.sin(this.age * way) * r });
    return { to: loop, at, within: 100, stays: some(0.8, 1.5), pace: 0.8 };
  }

  /** Where it is while there's nothing to do for it. Once it's `placed`, it stays there. */
  private idle?: { step: Step; placed: boolean; until: number };
  /** Who it looks at meanwhile. */
  private looks?: Other;

  get idles() {
    return this.where === "name" && !!this.idle;
  }

  /** Takes its place at the name if nothing is left for it. Until then it drifts in its own part of the
   * window, so they stay spread out, and looks at who's at work. */
  private watches(making: Making): Step {
    const { crowd } = this;
    const placed = crowd.name.top < innerHeight * 0.75 && !making.needs(this);
    const how = { within: Infinity, stays: 0.15, pace: 2.6 * crowd.pace };
    this.looks = making.busy(this.looks);
    if (placed && !this.idle?.placed) this.idle = { step: this.over(0), placed, until: Infinity };
    else if (!placed && (!this.idle || this.idle.placed || this.age > this.idle.until)) {
      const spot = crowd.roomy(this, () => {
        const x = innerWidth * (0.05 + (0.9 * (this.seat + Math.random())) / crowd.many);
        // no long ways for nothing
        return { x: clamp(x, this.x.at - 500, this.x.at + 500), y: clamp(innerHeight * some(0.2, 0.9), this.y.at - 200, this.y.at + 200) };
      });
      const at = () => (this.looks ? { x: this.looks.x.at, y: this.looks.y.at } : middle(crowd.name));
      this.idle = { step: { to: () => spot, at, stays: 0 }, placed, until: this.age + some(4, 8) };
    }
    return { ...this.idle!.step, ...how };
  }

  private *leaves(): Generator<Step, void> {
    const { x, y } = { x: this.x.at, y: this.y.at };
    yield { to: () => ({ x, y }), at: () => middle(this.crowd.button), within: Infinity, stays: late(0, 0.7) };
    yield { ...this.gone(Infinity), pace: some(0.8, 1.3) };
  }

  private *installs(wait: number): Generator<Step, void> {
    const waits = (stays: number): Step => {
      const far = this.far;
      return { ...this.around(() => far + Math.sin(this.age * 0.9) * 0.03), stays };
    };
    yield { ...this.gone(wait), within: Infinity };
    if (Math.random() < 0.4) yield this.roams();
    for (;;) {
      yield waits(some(0.3, 1.2));
      if (Math.random() < 0.25 + this.shy * 0.5) {
        // nearly there, a few short tries, and back
        const near = some(0.1, 0.18);
        yield { ...this.around(() => near + Math.sin(this.time * 7) * 0.025), stays: some(0.8, 1.3) };
        yield waits(some(0.4, 1.4));
      }
      yield { ...this.around(() => 0), stays: 0.55, presses: true, as: "hand" };
      yield waits(some(2, 5));
      yield this.gone(some(0.5, 3));
    }
  }

  private *plays(wait: number): Generator<Step, void> {
    const { crowd } = this;
    const { letters } = crowd.footer;
    if (wait) {
      // lingers where it is, and has a look around
      const { x, y } = { x: clamp(this.x.at, 30, innerWidth - 30), y: this.y.at };
      yield { to: () => ({ x, y: clamp(y, 40, innerHeight - 40) }), at: () => middle(crowd.name), within: Infinity, stays: wait };
      yield this.roams();
      if (Math.random() < 0.35) yield this.roams();
    }
    for (;;) {
      const { making } = crowd;
      const task = making?.next(this, crowd.others);
      if (task) {
        this.idle = undefined;
        yield* making!.work(task, this);
        continue;
      }
      if (crowd.making) {
        yield this.watches(crowd.making);
        continue;
      }
      // the footer is made, and it's where it should be already
      if (this.idle?.placed) yield { ...this.idle.step, stays: some(2, 6) };
      this.idle = undefined;
      const free = letters.flatMap((l, i) => (l.held || l.mine || crowd.wanted(i) ? [] : [i]));
      if (free.length && !crowd.rests && crowd.name.top < innerHeight * 0.75) {
        crowd.rests = some(10, 18);
        const letter = free[Math.floor(Math.random() * free.length)];
        yield { ...this.grips(letter), stays: some(1.2, 2.4), within: 10, letter };
      }
      yield this.over(some(2, 6));
    }
  }

  /** Above the first letters or below the last ones, where there's room. */
  private over(stays: number): Step {
    const { crowd } = this;
    const u = 0.05 + (0.9 * (this.seat + Math.random())) / crowd.many;
    const v = u < 0.52 ? 0.02 - this.shy * 0.24 - some(0, 0.08) : some(0.86, 0.95);
    return {
      to: () => ({ x: crowd.name.left + crowd.name.width * u, y: Math.min(crowd.name.top + crowd.name.height * v, innerHeight - 34) }),
      at: () => {
        const m = middle(crowd.name);
        return { x: mix(m.x, this.x.at, 0.6), y: m.y };
      },
      stays,
    };
  }

  /** Where it takes a letter. */
  grips(letter: number) {
    const [gx, gy] = GRIPS[letter];
    const lean = some(-0.5, 0.5);
    const on = (x: number, y: number) => () => {
      const r = this.crowd.footer.letters[letter].el.getBoundingClientRect();
      return { x: r.left + r.width * x, y: r.top + r.height * y };
    };
    return { to: on(gx, gy), at: on(gx + lean, 0.46), as: "fist" as const };
  }

  get letter() {
    return this.step?.letter;
  }

  get about() {
    return this.x.at > -40 && this.x.at < innerWidth + 40;
  }

  frame(dt: number) {
    const { step } = this;
    const to = step.to();
    this.age += dt;
    this.time += dt;
    const { letter } = step;
    // it makes way for you and for the others, unless it has to be right there
    const exact = step.busy || step.presses || letter !== undefined;
    const you = exact ? { x: 0, y: 0 } : this.crowd.shoves(this.x.at, this.y.at);
    const off = exact ? you : this.crowd.apart(this, you);
    const by = Math.hypot(this.x.at - to.x, this.y.at - to.y) - Math.hypot(off.x, off.y);
    // a moment before it gets there, as it does over a button
    this.look.as(step.as && (this.there || step.holds || by < (step.letter === undefined ? 60 : 16)) ? step.as : "arrow");
    if (!this.there && by < (step.within ?? 14)) {
      this.there = true;
      this.time = 0;
      if (letter !== undefined) this.crowd.footer.letters[letter].held = true;
    }
    // what it holds, it stays on
    const holds = this.there && letter !== undefined;
    [this.x.to, this.y.to] = [to.x + off.x, to.y + off.y];
    // your pointer and the letters are as quick at any pace
    const pace = holds ? 0.2 * this.crowd.pace : you.x || you.y ? 0.8 * this.crowd.pace : (step.pace ?? this.pace) * this.longer;
    const bounce = step.busy ? 0 : 0.12;
    this.x.step(dt, bounce, pace);
    this.y.step(dt, bounce, step.busy ? pace : pace * 0.8);
    if (step.at) this.face(step.at(), holds ? 0 : 1);
    else this.straight();
    this.turn.step(dt, 0.35, 0.75, 0.002);
    step.each?.(this.there ? this.time : 0);
    const down = holds || !!step.holds || (!!step.presses && this.there && this.time > 0.2 && this.time < 0.36);
    if (down && step.presses && !this.el.classList.contains("pressed"))
      this.ring.animate({ transform: ["scale(0.2)", "scale(1)"], opacity: [0.9, 0] }, { duration: 550, easing: "cubic-bezier(0.05, 0.7, 0.1, 1)" });
    this.el.classList.toggle("pressed", down);
    // no hand is ever quite still
    this.draw(holds || step.busy ? 0 : 2.5);
    // it may have been called away meanwhile
    if (this.step === step && this.there && this.time > step.stays) this.next();
  }

  /** Turns to where it's going while it's quick, and to `at` once it slows down. */
  private face(at: Point, free: number) {
    const [dx, dy] = [at.x - this.x.at, at.y - this.y.at];
    const by = Math.hypot(dx, dy) || 1;
    const quick = free / 260;
    const want = Math.atan2(dy / by + this.y.speed * quick, dx / by + this.x.speed * quick) + Math.sin(this.age * 1.1) * 0.14 * free;
    turn(this.turn, want);
  }

  /** As pointers are, with a hand's worth of lean. */
  private straight() {
    turn(this.turn, usual(this.look.kind) + Math.sin(this.age * 1.1) * 0.08);
  }

  private draw(sways: number) {
    const x = this.x.at + Math.sin(this.age * 1.3) * sways;
    const y = this.y.at + Math.sin(this.age * 1.7 + 1) * sways;
    this.el.style.transform = `translate3d(${x.toFixed(1)}px, ${y.toFixed(1)}px, 0)`;
    this.look.turn(this.turn.at);
  }
}
export class Crowd {
  button = new DOMRect();
  name = new DOMRect();
  /** Where the words below the button begin. */
  words = 0;
  readonly many = innerWidth < 860 ? 6 : PASTELS.length;
  private el = document.createElement("div");
  private you = document.createElement("div");
  private look: Look;
  private turn = new Spring(usual("arrow"));
  others: Other[];
  private where: Where = "away";
  /** Once you've pressed the button, they have no reason to stay around it. */
  private installed = false;
  /** The footer, until it's made. */
  making: Making | null = null;
  pointer: Point | null = null;
  /** From 0 to 1, how much you hurry them. */
  private hurry = 0;
  pace = 1;
  /** Seconds until someone may lift a letter again. */
  rests = 0;
  /** Seconds until Windows' own pointer is back. */
  private leaves = 0;

  constructor(private end: HTMLElement, private install: HTMLElement, readonly footer: Footer, builds: boolean) {
    this.el.className = "crowd";
    this.el.ariaHidden = "true";
    this.others = shuffled(PASTELS).slice(0, this.many).map((c, n) => new Other(c, this, n));
    this.you.className = "you";
    this.you.hidden = true;
    const plain = document.querySelector(".hand svg")!.cloneNode(true) as SVGElement;
    // as large as the real one, with its tip in the same place
    plain.setAttribute("width", "15.600");
    plain.setAttribute("height", "20.800");
    plain.style.cssText = "left:-1.300px;top:-1px";
    plain.setAttribute("class", "plain");
    this.you.append(plain);
    this.look = new Look(this.you, BLUE);
    this.el.append(...this.others.map((o) => o.el), this.you);
    document.body.append(this.el);
    this.build(builds);

    install.addEventListener("click", () => (this.installed = true));
    const move = (e: PointerEvent) => {
      this.pointer = e.pointerType === "mouse" ? { x: e.clientX, y: e.clientY } : null;
      // right away, as a pointer that lags feels broken
      const over = (e.target as Element).closest?.("a, button") || this.under(e) >= 0;
      this.look.as(footer.letters.some((l) => l.mine) ? "fist" : over ? "hand" : "arrow");
      if (this.pointer) this.you.style.transform = `translate3d(${e.clientX}px, ${e.clientY}px, 0)`;
    };
    addEventListener("pointermove", move, { passive: true });
    addEventListener(
      "wheel",
      (e) => {
        const left = document.documentElement.scrollHeight - innerHeight - scrollY;
        // Firefox may count in lines
        if (e.deltaY > 0 && left < 2) this.hurry = clamp(this.hurry + (e.deltaY * (e.deltaMode ? 33 : 1)) / 550);
      },
      { passive: true },
    );
    addEventListener("pointerdown", (e) => {
      this.grab(e);
      move(e);
      this.you.classList.add("pressed");
    });
    for (const up of ["pointerup", "pointercancel", "dragend", "blur"]) 
      addEventListener(up, (e) => {
        this.you.classList.remove("pressed");
        footer.drop();
        if (e instanceof PointerEvent) move(e);
      });
    document.documentElement.addEventListener("pointerleave", () => (this.pointer = null));
  }

  /** Makes the footer, from the start, or has it done right away. */
  build(on: boolean) {
    this.making?.settleAll();
    if (!on) return;
    this.making = new Making(document.querySelector("body > footer")!, this.footer, this.many, () => {
      this.making = null;
      this.rests = some(4, 8);
    });
    // whoever is there already starts now
    if (this.where === "name") this.others.forEach((o) => o.quit());
  }

  /** The letter under your pointer, once the name has its colours. */
  private under(e: PointerEvent) {
    const { making } = this.footer;
    const on = !calm() && e.pointerType === "mouse" && (!making || making.fill) && (e.target as Element).closest?.(".rising");
    return on ? this.footer.at(e.clientX, e.clientY) : -1;
  }

  /** You take a letter, and whoever has it or is on the way to it has to look for something else. */
  private grab(e: PointerEvent) {
    const letter = e.button ? -1 : this.under(e);
    if (letter < 0) return;
    this.footer.grab(letter, e.clientX, e.clientY);
    this.others.forEach((o) => o.letter === letter && o.quit());
  }

  /** How far your pointer pushes someone who's at `x` and `y`. */
  shoves(x: number, y: number): Point {
    if (this.you.hidden || !this.pointer) return { x: 0, y: 0 };
    const [dx, dy] = [x - this.pointer.x, y - this.pointer.y];
    const by = Math.hypot(dx, dy) || 1;
    const push = clamp(1 - by / 110) * 90;
    return { x: (dx / by) * push, y: (dy / by) * push };
  }

  /** The same, with what the others add to it so nobody sits on top of someone else. */
  apart(me: Other, { x, y }: Point): Point {
    for (const o of this.others) {
      const [dx, dy] = [me.x.at - o.x.at, me.y.at - o.y.at];
      const by = Math.hypot(dx, dy);
      if (o === me || by > ROOM || !by) continue;
      const push = (1 - by / ROOM) * 80;
      x += (dx / by) * push;
      y += (dy / by) * push;
    }
    return { x, y };
  }

  /** Of a few places, the one with the most room around it. */
  roomy(me: Other, pick: () => Point) {
    const room = (p: Point) =>
      Math.min(...this.others.filter((o) => o !== me).flatMap((o) => [Math.hypot(p.x - o.x.at, p.y - o.y.at), Math.hypot(p.x - o.x.to, p.y - o.y.to)]));
    const all = Array.from({ length: 10 }, pick).map((p) => [room(p), p] as const);
    return all.reduce((a, b) => (b[0] > a[0] ? b : a))[1];
  }

  wanted(letter: number) {
    return this.others.some((o) => o.letter === letter);
  }

  /** There's still something of it to be seen. */
  get about() {
    return !this.you.hidden || this.others.some((o) => o.about);
  }

  frame(dt: number) {
    // it may be turned on meanwhile
    this.el.hidden = calm();
    if (this.el.hidden) {
      this.making?.settleAll();
      this.footer.drop();
      return document.documentElement.classList.remove("ours");
    }
    const end = this.end.getBoundingClientRect();
    this.point(dt, end.top);
    this.button = this.install.getBoundingClientRect();
    this.words = this.end.querySelector(":scope > p")!.getBoundingClientRect().top;
    this.name = document.querySelector(".rising")!.getBoundingClientRect();
    const where = end.top > innerHeight * 0.35 ? "away" : this.button.bottom <= innerHeight * 0.3 ? "name" : this.installed ? "away" : "install";
    if (where !== this.where) {
      const seats = shuffled([...this.others.keys()]);
      this.others.forEach((o, i) => o.go(where, seats[i]));
    }
    this.where = where;
    this.hurry = clamp(this.hurry - dt * 0.6);
    this.rests = clamp(this.rests - dt, 0, 99);
    const pace = where === "name" && this.making ? mix(MAKES, RUSH, this.hurry) : PACES[where];
    this.pace = mix(this.pace, pace, 1 - Math.exp(-dt * 6));
    this.others.forEach((o) => o.frame(dt * this.pace));
  }

  /** Yours turns to the button when it's around, and clicks where its tip is either way. */
  private aim(dt: number, { x, y }: Point) {
    const { button: b } = this;
    const by = Math.hypot(x - clamp(x, b.left, b.right), y - clamp(y, b.top, b.bottom));
    const m = middle(b);
    // on the button it stays as it came
    if (by > NEAR) turn(this.turn, usual(this.look.kind));
    else if (by) turn(this.turn, Math.atan2(m.y - y, mix(m.x, x, 0.45) - x));
    this.turn.step(dt, 0.25, 0.5, 0.002);
    this.look.turn(this.turn.at);
  }

  private point(dt: number, top: number) {
    const { you, pointer } = this;
    const on = !!pointer && pointer.y >= top;
    if (on && you.hidden) {
      you.hidden = false;
      // has to be drawn as it was once, or there's nothing to turn blue
      you.getBoundingClientRect();
    }
    if (pointer) this.aim(dt, pointer);
    this.leaves = on ? 0.25 : clamp(this.leaves - dt);
    you.classList.toggle("blue", on);
    if (!pointer || !this.leaves) you.hidden = true;
    document.documentElement.classList.toggle("ours", !you.hidden);
  }
}
