// One scroll, one step. On the stage a scroll goes to the next stop, however long or hard it was.
// Below the stage the page just scrolls, with a little weight.

import { Spring, calm, clamp, mix } from "./motion";

/** How far apart two stops are, in heights of the window. Only fingers and the scrollbar notice. */
const GAP = 0.4;

export class Scroll {
  /** The stop it's at. */
  at = 0;
  private high: number;
  private y = new Spring(0);
  private length = 0.5;
  private moves = false;
  private put = 0;
  private touching = false;
  private rest = 0;
  // the last push of the wheel or trackpad
  private last = -9999;
  private stepped = -9999;
  private usual = 0;
  private before = 0;
  private way = 0;
  private sum = 0;
  private done = false;
  /** Whether what still arrives belongs to a push that was already used. */
  private spent = false;

  constructor(
    trip: HTMLElement,
    private stage: HTMLElement,
    private count: number,
    /** Milliseconds a stop wants before a wheel that keeps turning goes on. */
    private wait: (stop: number) => number,
    /** Sideways, for who's interested. Says whether it was. */
    private aside: (dx: number) => boolean,
  ) {
    this.high = stage.clientHeight;
    trip.style.height = `${((count - 1) * GAP + 1) * 100}svh`;
    // fingers scroll by themselves, and come to rest at one of these
    for (let i = 0; i < count; i++) {
      const stop = document.createElement("i");
      stop.className = "stop";
      stop.style.top = `${i * GAP * 100}svh`;
      trip.append(stop);
    }
    this.sync();
    addEventListener("scroll", () => this.sync(), { passive: true });
    addEventListener("wheel", (e) => this.wheel(e), { passive: false });
    addEventListener("keydown", (e) => this.key(e));
    addEventListener("touchstart", () => ((this.touching = true), this.stop()), { passive: true });
    for (const t of ["touchend", "touchcancel"]) addEventListener(t, () => ((this.touching = false), this.settle()));
    addEventListener("resize", () => {
      if (stage.clientHeight === this.high) return;
      const on = scrollY <= this.stopAt(count - 1) + 2;
      this.high = stage.clientHeight;
      this.stop();
      if (on) scrollTo(0, this.stopAt(this.at));
    });
  }

  private stopAt(i: number) {
    return i * GAP * this.high;
  }

  /** Where the stage has scrolled out of sight. */
  private get end() {
    return this.stopAt(this.count - 1) + this.high;
  }

  private sync() {
    if (this.stage.clientHeight === this.high) this.at = clamp(Math.round(scrollY / (GAP * this.high)), 0, this.count - 1);
    // someone took the scrollbar
    if (this.moves && Math.abs(scrollY - this.put) > 3) this.stop();
    this.settle();
  }

  /** Nothing rests halfway between the stage and what's below. */
  private settle() {
    clearTimeout(this.rest);
    this.rest = setTimeout(() => {
      const [from, to] = [this.stopAt(this.count - 1), this.end];
      if (this.moves || this.touching || scrollY < from + 3 || scrollY > to - 3) return;
      this.glide(scrollY > (from + to) / 2 ? to : from);
    }, 200);
  }

  private stop() {
    this.moves = false;
    document.documentElement.style.scrollSnapType = "";
  }

  private glide(to: number, length = 1) {
    if (!this.moves) {
      this.y.at = scrollY;
      this.y.speed = 0;
    }
    this.y.to = to;
    this.length = length;
    this.moves = true;
    this.put = scrollY;
    document.documentElement.style.scrollSnapType = "none";
  }

  go(stop: number) {
    this.stop();
    scrollTo(0, this.stopAt(clamp(stop, 0, this.count - 1)));
    this.sync();
  }

  step(way: number) {
    const last = this.stopAt(this.count - 1);
    if (scrollY > last + 3 || (this.moves && this.y.to > last)) this.glide(way > 0 ? this.end : last);
    else if (this.at + way >= this.count) this.glide(this.end);
    else this.go(this.at + way);
  }

  private get staged() {
    return scrollY < this.end - 3;
  }

  private wheel(e: WheelEvent) {
    if (e.defaultPrevented || e.ctrlKey) return;
    const unit = e.deltaMode === 1 ? 36 : e.deltaMode === 2 ? this.high : 1;
    const [dx, dy] = [e.deltaX * unit, e.deltaY * unit];
    if (Math.abs(dx) > Math.abs(dy)) {
      if (this.staged && this.aside(dx)) e.preventDefault();
      return;
    }
    if (!dy || inside(e.target as Element, dy)) return;
    const pushed = this.pushed(dy, e.timeStamp);
    const onto = scrollY <= this.end + 3 && dy < 0;
    if (this.staged || onto) {
      e.preventDefault();
      if (!pushed) return;
      this.spent = true;
      this.step(Math.sign(dy));
      return;
    }
    if (calm()) return;
    e.preventDefault();
    // the push that left the stage ends there
    if (pushed) this.spent = false;
    if (this.spent) return;
    const most = document.documentElement.scrollHeight - innerHeight;
    this.glide(clamp((this.moves ? this.y.to : scrollY) + dy, this.end, most), 0.5);
  }

  /** Whether that's a new push, and not what a trackpad still sends after the last one. */
  private pushed(d: number, now: number) {
    const [size, way] = [Math.abs(d), Math.sign(d)];
    if (now - this.last > 150 || way !== this.way) {
      this.done = false;
      this.sum = 0;
      this.usual = size;
    }
    // a wheel always sends the same, a trackpad fades out
    const wheel = size >= 60 && size === this.before;
    const harder = size > this.usual * 1.5 + 6;
    this.usual = mix(this.usual, size, 0.2);
    [this.last, this.before, this.way] = [now, size, way];
    this.sum += size;
    const since = now - this.stepped;
    if (this.done ? !(wheel || harder) || since < this.wait(this.at) : since < 180 || this.sum < 10) return false;
    this.done = true;
    this.stepped = now;
    return true;
  }

  private key(e: KeyboardEvent) {
    if (e.defaultPrevented || e.ctrlKey || e.metaKey || e.altKey) return;
    const on = e.target as Element;
    if (on.closest?.("input, textarea") || (e.key === " " && on.closest?.("button, a"))) return;
    const down = e.key === "ArrowDown" || e.key === "PageDown" || (e.key === " " && !e.shiftKey);
    const up = e.key === "ArrowUp" || e.key === "PageUp" || (e.key === " " && e.shiftKey);
    if (!(down || up) || !(this.staged || (up && scrollY <= this.end + 3))) return;
    e.preventDefault();
    const now = e.timeStamp;
    if (e.repeat && now - this.stepped < this.wait(this.at)) return;
    this.stepped = now;
    this.step(down ? 1 : -1);
  }

  frame(dt: number) {
    if (!this.moves) return;
    if (calm()) this.y.jump();
    this.y.step(dt, 0, this.length, 0.4);
    this.put = this.y.at;
    scrollTo(0, this.y.at);
    if (!this.y.moving) this.stop();
  }
}

/** Whether something under the pointer can scroll that way itself. */
function inside(el: Element | null, d: number) {
  for (; el && el !== document.body; el = el.parentElement) {
    if (el.scrollHeight <= el.clientHeight + 1 || !/auto|scroll/.test(getComputedStyle(el).overflowY)) continue;
    if (d < 0 ? el.scrollTop > 0 : el.scrollTop + el.clientHeight < el.scrollHeight - 1) return true;
  }
  return false;
}
