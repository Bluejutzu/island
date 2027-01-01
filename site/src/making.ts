// The footer, made while you watch, as in a shared design: one draws a frame and types, and while
// that goes on others come to the same block and set its spacing, its size, its font and its colours.
// All of it starts with stock looks, the `raw` classes. What a block takes up on the page stays the
// same meanwhile, and links work before they're typed.

import type { Other, Point, Step } from "./crowd";
import { SETS, type Footer } from "./footer";
import { css } from "./flow";
import { clamp, some } from "./motion";

type State = "waits" | "runs" | "done";

interface Task {
  el: HTMLElement;
  block?: Block;
  /** Begins a block, rather than helping with one. */
  starts?: boolean;
  /** Whether there's enough to work on yet. */
  when?: () => boolean;
  run: (who: Other) => Generator<Step, void>;
  /** Makes it look done, from wherever it is. */
  finish?: () => void;
  state: State;
  /** Who's at it, or in line for it while it waits. */
  who?: Other;
}

/** Something with a frame, which several of them work on. */
interface Block {
  el: HTMLElement;
  parts: HTMLElement[];
  /** Where its frame is in the window. */
  around: () => DOMRect;
  /** The size of the frame now, and what it should be. Only for the ones that don't follow their text. */
  size: { w: number; h: number };
  want: { w: number; h: number };
  box?: HTMLElement;
  open: boolean;
}

const FONTS = [
  ["Times New Roman", '"Times New Roman", serif'],
  ["Courier New", '"Courier New", monospace'],
  ["Arial", "Arial, sans-serif"],
  ["Parkinsans", "var(--head)"],
];
/** The same for the words above, where the last one is what they have anyway. */
const BODY = [...FONTS.slice(0, 3).map(([, f]) => f), '"Geist Variable", sans-serif'];
const RAW = ["raw-gap", "raw-font", "raw-head", "raw-small"];
/** Which colours are tried, and the last one stays. */
const TRIES = [2, 1, 0];
const HEADS = ["#f5f5f5", "#ffc49a", "#8a8a8e"];
const STOCK = "#d9d9d9";
const FILLS = [STOCK, "linear-gradient(90deg, #9fdcf5, #cbb8ff)", "linear-gradient(90deg, #ffc49a, #ef5b58 55%, #a552d8)"];
const BLUR = 90;
/** How large the name is at first. */
const SMALL = 0.4;
/** Between a text and its frame. */
const PAD = 10;

const swatch = (set: number) => `linear-gradient(135deg, ${SETS[set].map((c) => css(c)).join(", ")})`;
const swatches = (all: string[]) => all.map((c) => `<span style="background:${c}"></span>`).join("");

/** Takes a text apart into its letters, and gives them back with what puts it together again. */
function letters(el: HTMLElement) {
  const texts: Text[] = [];
  const walk = document.createTreeWalker(el, NodeFilter.SHOW_TEXT);
  while (walk.nextNode()) if (walk.currentNode.textContent!.trim()) texts.push(walk.currentNode as Text);
  const runs = texts.map((text) => {
    const run = document.createElement("span");
    run.append(
      ...[...text.data].map((c) => {
        const ch = document.createElement("span");
        ch.className = "ch";
        ch.textContent = c;
        return ch;
      }),
    );
    text.replaceWith(run);
    return run;
  });
  return {
    parts: [...el.querySelectorAll<HTMLElement>(".ch, img, .github")],
    whole: () => runs.forEach((run, i) => run.replaceWith(texts[i])),
  };
}

export class Making {
  private tasks: Task[] = [];
  private blocks: Block[] = [];
  private name: HTMLElement;
  /** It can be made again, and then the one before shouldn't listen anymore. */
  private listens = new AbortController();

  constructor(private el: HTMLElement, private footer: Footer, private many: number, private done: () => void) {
    const q = (s: string) => el.querySelector<HTMLElement>(s)!;
    const { signal } = this.listens;
    el.classList.add("making");
    footer.making = { fill: 0, climbs: new Set() };

    const word = this.word(q(".rising"));
    const [first, ...others] = [...el.querySelectorAll<HTMLElement>(".columns nav")].map((nav) => () => this.text(nav, 13, 1.45));
    const navs = [first()];
    const brand = this.text(q(".columns > div"), 17, 0.68);
    navs.push(...others.map((make) => make()));
    this.under(q(".under"));
    this.small(q(".small"));
    this.styles(q(".columns"), [brand, ...navs], navs);

    const name = (this.name = word.el);
    const paint = this.add({
      el: name,
      when: () => this.over(word),
      run: (who) => this.paint(who, name),
      finish: () => (footer.making!.fill = 1),
    });
    // one after the other, or they would all end up on the right
    let before = paint;
    for (const i of [3, 4, 5]) {
      const last = before;
      const climb = () => void footer.making!.climbs.add(i);
      before = this.add({
        el: name,
        when: () => last.state === "done" && !footer.letters[i].mine,
        *run(who) {
          yield { ...who.grips(i), stays: 0.8, within: 10, letter: i, each: (t) => t > 0 && climb() };
        },
        finish: climb,
      });
    }

    // whoever wants a link doesn't have to wait for it
    el.addEventListener("pointermove", (e) => {
      const link = (e.target as Element).closest("a");
      const block = link && this.blocks.find((b) => b.el.contains(link));
      if (!block || !this.footer.making) return;
      this.tasks.forEach((t) => t.block === block && this.settle(t));
      this.plain(block.el);
    }, { signal });
    el.addEventListener("focusin", () => this.settleAll(), { signal });
    addEventListener("resize", () => this.settleAll(), { signal });
  }

  private add(task: Omit<Task, "state">) {
    const all: Task = { ...task, state: "waits" };
    this.tasks.push(all);
    return all;
  }

  private block(el: HTMLElement, parts: HTMLElement[], around?: (b: Block) => DOMRect) {
    parts.forEach((p) => p.classList.remove("on"));
    const b: Block = {
      el,
      parts,
      around: () => {
        if (around) return around(b);
        const r = el.getBoundingClientRect();
        return new DOMRect(r.left - PAD, r.top - PAD, b.size.w + 2 * PAD, b.size.h + 2 * PAD);
      },
      size: { w: 0, h: 0 },
      want: { w: 0, h: 0 },
      open: false,
    };
    this.blocks.push(b);
    return b;
  }

  /** How much of it is typed. */
  private typed(b: Block) {
    return b.parts.filter((p) => p.classList.contains("on")).length / b.parts.length;
  }

  private over(b: Block) {
    return this.tasks.every((t) => t.block !== b || t.state === "done");
  }

  /** Something to do that's in sight, and that nobody else is in line for or closer to. If there's
   * nothing yet, they get in line for what comes later. */
  next(who: Other, all: Other[]) {
    const free: Task[] = [];
    for (const t of this.tasks) {
      if (t.state !== "waits") continue;
      const r = t.el.getBoundingClientRect();
      // nobody saw it, so nobody has to do it
      if (r.bottom < 0) this.settle(t);
      else if (r.top < innerHeight - 70 && (!t.when || t.when())) free.push(t);
    }
    const far = (t: Task, o: Other) => {
      const r = t.el.getBoundingClientRect();
      return Math.hypot(r.left + r.width / 2 - o.x.at, r.top + r.height / 2 - o.y.at);
    };
    const others = all.filter((o) => o !== who && o.idles);
    const taken = (t: Task) => t.who !== who && !!t.who?.idles;
    const nearest = (t: Task) => t.who === who || others.every((o) => far(t, o) >= far(t, who));
    const near = (a: Task, b: Task) => far(a, who) - far(b, who);
    const mine = free.filter((t) => !taken(t) && nearest(t)).sort(near);
    // some are kept free to help
    const begun = this.tasks.filter((t) => t.starts && t.state === "runs").length;
    const task = mine.find((t) => !t.starts) ?? (begun < this.many - 2 ? mine[0] : undefined);
    if (!task && !this.tasks.some((t) => t.state === "waits" && t.who === who)) {
      const later = this.tasks.filter((t) => t.state === "waits" && !free.includes(t) && !taken(t)).sort(near)[0];
      if (later) later.who = who;
    }
    return task;
  }

  /** Whether they're in line for something that isn't at the name, where they wait anyway. */
  needs(who: Other) {
    return this.tasks.some((t) => t.state === "waits" && t.who === who && t.el !== this.name);
  }

  /** Someone at work to look at: the same one as before, for as long as they're at it. */
  busy(before?: Other) {
    const all = this.tasks.flatMap((t) => (t.state === "runs" ? [t.who!] : []));
    return before && all.includes(before) ? before : all[Math.floor(Math.random() * all.length)];
  }

  *work(task: Task, who: Other): Generator<Step, void> {
    task.state = "runs";
    task.who = who;
    try {
      yield* task.run(who);
    } finally {
      for (const e of who.things.splice(0)) this.away(e);
      this.finish(task);
    }
  }

  private finish(task: Task) {
    const { block } = task;
    task.finish?.();
    task.state = "done";
    if (block && this.over(block)) {
      if (block.box) this.away(block.box);
      block.box = undefined;
      block.el.style.height = "";
    }
    if (!this.footer.making || this.tasks.some((t) => t.state !== "done")) return;
    this.blocks.forEach((b) => this.plain(b.el));
    this.el.classList.remove("making");
    this.footer.making = null;
    this.listens.abort();
    this.done();
  }

  private settle(task: Task) {
    if (task.state === "runs") task.who!.quit();
    else if (task.state === "waits") this.finish(task);
  }

  settleAll() {
    this.tasks.forEach((t) => this.settle(t));
  }

  /** As the page has it, with nothing left of what they set. */
  private plain(el: HTMLElement) {
    el.classList.remove(...RAW);
    el.removeAttribute("style");
    el.querySelector("p")?.removeAttribute("style");
  }

  private make(colour: string, kind: string, html = "") {
    const e = document.createElement("div");
    e.className = kind;
    e.ariaHidden = "true";
    e.style.setProperty("--who", colour);
    e.innerHTML = html;
    this.el.append(e);
    return e;
  }

  /** Puts something of theirs onto the footer, until they're done. */
  private put(who: Other, kind: string, html = "") {
    const e = this.make(who.colour, kind, html);
    who.things.push(e);
    return e;
  }

  /** Lays it at a place in the window. */
  private place(e: HTMLElement, x: number, y: number) {
    const b = this.el.getBoundingClientRect();
    e.style.left = `${x - b.left}px`;
    e.style.top = `${y - b.top}px`;
  }

  private away(e: HTMLElement) {
    e.animate({ opacity: [1, 0] }, { duration: 220, fill: "forwards" }).onfinish = () => e.remove();
  }

  /** Lays the frame of a block around it, in the colour of who's at it. */
  private lay(b: Block, who?: Other, r = b.around()) {
    b.box ??= this.make(who?.colour ?? "#fff", "box", "<i></i><i></i><i></i><i></i><b></b>");
    if (who) b.box.style.setProperty("--who", who.colour);
    this.place(b.box, r.left, r.top);
    b.box.style.width = `${r.width}px`;
    b.box.style.height = `${r.height}px`;
    b.box.lastElementChild!.textContent = `${Math.round(r.width)} × ${Math.round(r.height)}`;
  }

  /** Drags a frame around something. */
  private *frame(who: Other, b: Block, along?: (x: number, y: number) => void): Generator<Step, void> {
    const corner = (k: number) => () => {
      const r = b.around();
      return { x: r.left + r.width * k, y: r.top + r.height * k };
    };
    yield { to: corner(0), busy: true, as: "cross", stays: 0.15, within: 8, pace: 0.95 };
    const each = (t: number) => {
      const r = b.around();
      const [w, h] = t > 0 ? [r.width, r.height] : [Math.max(0, who.x.at - r.left), Math.max(0, who.y.at - r.top)];
      this.lay(b, who, new DOMRect(r.left, r.top, w, h));
      b.box!.classList.add("sizing");
      along?.(clamp(w / r.width), clamp(h / r.height));
    };
    yield { to: corner(1), busy: true, holds: true, as: "cross", stays: 0.12, within: 6, pace: 1.15, each };
    b.box?.classList.remove("sizing");
  }

  /** Drags the lower right corner of a frame, or only its right side. */
  private *drags(who: Other, b: Block, to: () => Point, set: (done: boolean) => void, as: "corner" | "wide" = "corner"): Generator<Step, void> {
    const from = () => {
      const r = b.around();
      return { x: r.right, y: as === "wide" ? r.top + r.height / 2 : r.bottom };
    };
    yield { to: from, busy: true, as, stays: 0.3, within: 5, pace: 0.85 };
    const each = (t: number) => {
      set(t > 0);
      this.lay(b, who);
      b.box!.classList.add("sizing");
    };
    yield { to, busy: true, holds: true, as, stays: 0.35, within: 3, pace: 1.3, each };
    b.box?.classList.remove("sizing");
  }

  /** Types letters as a person does, about so many a second, and the pointer goes along. */
  private *types(who: Other, parts: HTMLElement[], rate: number, each?: () => void): Generator<Step, void> {
    const caret = this.put(who, "caret");
    // a look at the empty frame first, uneven strokes, and a breath between words and lines
    let at = 0.5;
    const when = parts.map((p, i) => {
      const before = parts[i - 1];
      const breath = before && (before.textContent === " " || before.parentElement !== p.parentElement);
      return (at += (some(0.5, 1.5) + (breath ? 1.6 : 0)) / rate);
    });
    let n = 0;
    let typed = 0;
    const last = () => parts[Math.max(0, n - 1)].getBoundingClientRect();
    yield {
      to: () => ({ x: (n ? last().right : last().left) + 17, y: last().top + last().height * 0.55 }),
      busy: true,
      as: "text",
      within: Infinity,
      stays: at + 0.5,
      pace: 0.32,
      each: (t) => {
        for (; n < parts.length && t > when[n]; n++) {
          parts[n].classList.add("on");
          typed = t;
        }
        // steady while it types, and blinks when it waits
        caret.style.opacity = t - typed < 0.3 || (t - typed) % 1 < 0.5 ? "1" : "0";
        const r = last();
        // the big letters have a lot of air above and below
        const air = r.height > 90 ? r.height * 0.1 : 0;
        this.place(caret, n ? r.right + 1 : r.left, r.top + air * 0.7);
        caret.style.height = `${r.height - air * 2}px`;
        each?.();
      },
    };
    caret.remove();
  }

  /** Goes through what's in a popout, and stays with the last one. */
  private *picks(rows: HTMLElement[], pick: (row: number) => void, each?: () => void): Generator<Step, void> {
    let now = -1;
    for (const [i, row] of rows.entries()) {
      const last = i === rows.length - 1;
      yield {
        to: () => {
          const r = row.getBoundingClientRect();
          return { x: r.left + Math.min(r.width * 0.6, 90), y: r.top + r.height * 0.55 };
        },
        busy: true,
        as: "hand",
        stays: last ? 0.9 : 0.65,
        within: 9,
        pace: 0.8,
        presses: last,
        each: (t) => {
          if (t > 0 && now !== i) {
            rows[now]?.classList.remove("on");
            row.classList.add("on");
            pick((now = i));
          }
          each?.();
        },
      };
    }
  }

  /** One of the columns: typed by one, and set right by another meanwhile. */
  private text(el: HTMLElement, rate: number, wide: number) {
    const { parts, whole } = letters(el);
    const b = this.block(el, parts);
    const p = el.querySelector("p");
    const set = (w: number, h: number) => {
      b.size = { w, h };
      if (p) p.style.maxWidth = `${w + 1}px`;
    };
    const { frame, types } = this;
    this.add({
      el,
      block: b,
      starts: true,
      run: function* (this: Making, who: Other) {
        const at = el.getBoundingClientRect();
        const all = parts.map((e) => e.getBoundingClientRect());
        b.want = { w: Math.max(...all.map((r) => r.right)) - at.left, h: Math.max(...all.map((r) => r.bottom)) - at.top };
        // the rest of the page doesn't notice
        el.style.height = `${el.offsetHeight}px`;
        el.classList.add("raw-gap", "raw-font", "raw-head");
        set(Math.min(b.want.w * wide, el.offsetWidth + 8), b.want.h * 0.55);
        b.open = true;
        yield* frame.call(this, who, b);
        yield* types.call(this, who, parts, rate);
      }.bind(this),
      finish: () => {
        b.open = true;
        whole();
        parts.forEach((e) => e.classList.add("on"));
      },
    });
    this.add({
      el,
      block: b,
      when: () => this.typed(b) > 0.4,
      run: (who) => this.tidies(who, b, set),
      finish: () => {
        el.classList.remove("raw-gap");
        p?.removeAttribute("style");
      },
    });
    return b;
  }

  /** Pulls the lines apart, a little too far at first, and then the frame around them. */
  private *tidies(who: Other, b: Block, set: (w: number, h: number) => void): Generator<Step, void> {
    const { el, want } = b;
    const row = el.children[2];
    const gap = (g: number) => el.style.setProperty("--gap", g.toFixed(3));
    const top = (g: number) => {
      gap(g);
      return row.getBoundingClientRect().top - el.getBoundingClientRect().top;
    };
    const [long, start] = [top(1) - top(0), top(0)];
    const side = Math.min(b.size.w, want.w) * 0.85;
    const on = (g: number) => () => {
      const r = el.getBoundingClientRect();
      return { x: r.left + side, y: r.top + start + long * g };
    };
    yield { to: on(0), busy: true, as: "updown", stays: 0.35, within: 5, pace: 0.95 };
    const tag = this.put(who, "tag");
    const pulls = (g: number) => {
      gap(g);
      tag.textContent = `Gap ${Math.round(g * 8)}`;
      this.place(tag, who.x.at + 18, who.y.at - 11);
    };
    const each = () => pulls(clamp((who.y.at - on(0)().y) / long, 0, 1.7));
    yield { to: on(1.55), busy: true, holds: true, as: "updown", stays: 0.3, within: 3, pace: 1.1, each };
    yield { to: on(1), busy: true, holds: true, as: "updown", stays: 0.4, within: 1.5, pace: 0.9, each: (t) => (t > 0 ? pulls(1) : each()) };
    tag.remove();

    const goal = () => {
      const r = el.getBoundingClientRect();
      return { x: r.left + want.w + PAD, y: r.top + want.h + PAD };
    };
    yield* this.drags(who, b, goal, (done) => {
      const r = el.getBoundingClientRect();
      if (done) set(want.w, want.h);
      else set(Math.max(40, who.x.at - r.left - PAD), Math.max(30, who.y.at - r.top - PAD));
    });
  }

  /** What the columns have in common: their font, and the colour of their headings. */
  private styles(el: HTMLElement, all: Block[], navs: Block[]) {
    const below = (pop: HTMLElement, b: Block) => {
      const r = b.el.getBoundingClientRect();
      this.place(pop, Math.min(r.left - PAD, innerWidth - pop.offsetWidth - 20), el.getBoundingClientRect().bottom + 22);
    };
    const { put, picks, place } = this;
    const plain = (raw: string) => all.forEach((b) => b.el.classList.remove(raw));
    this.add({
      el,
      when: () => all.every((b) => b.open && this.typed(b) > 0.3),
      run: function* (this: Making, who: Other) {
        const pop = put.call(this, who, "pop row aa", `<small>Font</small>${BODY.map((f) => `<span style='font-family:${f}'>Aa</span>`).join("")}`);
        // in a narrow window some columns are below each other
        const left = (b: Block) => b.el.offsetLeft;
        below(pop, navs.find((b) => left(b) !== left(navs.at(-1)!)) ?? navs[0]);
        const rows = [...pop.querySelectorAll("span")];
        yield* picks.call(this, rows.slice(1), (i) => {
          if (i === rows.length - 2) plain("raw-font");
          else el.style.setProperty("--font", BODY[i + 1]);
        });
      }.bind(this),
      finish: () => {
        plain("raw-font");
        el.style.removeProperty("--font");
      },
    });
    this.add({
      el,
      when: () => navs.every((b) => b.open && this.typed(b) > 0.3),
      run: function* (this: Making, who: Other) {
        const heads = navs.map((b) => {
          const words = document.createRange();
          words.selectNodeContents(b.el.querySelector("h2")!);
          return [words, put.call(this, who, "box")] as const;
        });
        const pop = put.call(this, who, "pop row", `<small>Fill</small>${swatches(HEADS)}`);
        below(pop, navs.at(-1)!);
        yield* picks.call(
          this,
          [...pop.querySelectorAll("span")].slice(1),
          (i) => el.style.setProperty("--try", HEADS[i + 1]),
          () => {
            for (const [words, box] of heads) {
              const r = words.getBoundingClientRect();
              place.call(this, box, r.left - 3, r.top - 1);
              box.style.width = `${r.width + 6}px`;
              box.style.height = `${r.height + 2}px`;
            }
          },
        );
      }.bind(this),
      finish: () => {
        plain("raw-head");
        el.style.removeProperty("--try");
      },
    });
  }

  /** The small line: three of them type at once, one sets how it looks, and one spreads it. */
  private small(el: HTMLElement) {
    const spans = [...el.children].map((e) => letters(e as HTMLElement));
    const b = this.block(el, spans.flatMap((s) => s.parts), () => {
      const r = el.getBoundingClientRect();
      return new DOMRect(r.left - PAD, r.top - PAD, r.width + 2 * PAD, r.height + 2 * PAD);
    });
    const { frame, types, put, picks, place, lay, drags } = this;
    spans.forEach(({ parts, whole }, i) =>
      this.add({
        el,
        block: b,
        starts: !i,
        when: i ? () => b.open : undefined,
        run: function* (this: Making, who: Other) {
          if (!i) {
            b.want = { w: el.offsetWidth, h: el.offsetHeight };
            el.style.cssText = `height:${el.offsetHeight}px;width:max-content;max-width:100%`;
            el.classList.add("raw-small");
            yield* frame.call(this, who, b);
            b.open = true;
          }
          yield* types.call(this, who, parts, 13);
        }.bind(this),
        finish: () => {
          b.open = true;
          whole();
          parts.forEach((p) => p.classList.add("on"));
        },
      }),
    );
    const looks = this.add({
      el,
      block: b,
      when: () => this.typed(b) > 0.4,
      run: function* (this: Making, who: Other) {
        const all = [BODY[0], BODY[3], BODY[3]].map((f, i) => `${[17, 12, 14][i]}px/1.5 ${f}`);
        const pop = put.call(this, who, "pop row aa", `<small>Text</small>${all.map((f, i) => `<span style='font:${f};${i === 2 ? "opacity:0.7" : ""}'>Aa</span>`).join("")}`);
        const r = el.getBoundingClientRect();
        place.call(this, pop, Math.min(r.right + 30, innerWidth - pop.offsetWidth - 20), r.top + (r.height - pop.offsetHeight) / 2);
        yield* picks.call(
          this,
          [...pop.querySelectorAll("span")].slice(1),
          (i) => {
            el.style.font = i ? "" : all[1];
            if (i) el.classList.remove("raw-small");
          },
          () => lay.call(this, b, who),
        );
      }.bind(this),
      finish: () => {
        el.style.font = "";
        el.classList.remove("raw-small");
      },
    });
    this.add({
      el,
      block: b,
      when: () => looks.state === "done" && this.typed(b) > 0.6,
      run: function* (this: Making, who: Other) {
        const from = el.offsetWidth;
        // too narrow a window to have anything to spread
        if (b.want.w - from < 40) return;
        const goal = () => {
          const r = el.getBoundingClientRect();
          return { x: r.left + b.want.w + PAD, y: r.top + r.height / 2 };
        };
        const set = (done: boolean) =>
          (el.style.width = `${done ? b.want.w : clamp(who.x.at - PAD - el.getBoundingClientRect().left, from, b.want.w)}px`);
        yield* drags.call(this, who, b, goal, set, "wide");
      }.bind(this),
      finish: () => (el.style.width = ""),
    });
  }

  /** Just above the name, `part` of the way along it. */
  private above(name: HTMLElement, pop: HTMLElement, part: number) {
    const r = name.getBoundingClientRect();
    this.place(pop, r.left + r.width * part, r.top + r.height * 0.05 - pop.offsetHeight);
  }

  /** The name: typed small, pulled large by another, and a third one finds its font. */
  private word(name: HTMLElement) {
    const all = this.footer.letters.map((l) => l.el);
    const b = this.block(name, all, () => {
      const r = name.getBoundingClientRect();
      const [from, to] = [all[0].getBoundingClientRect().left, all.at(-1)!.getBoundingClientRect().right];
      return new DOMRect(from - 6, r.top + r.height * 0.06 - 6, to - from + 12, r.height * 0.8 + 12);
    });
    const { frame, types, put, picks, above, drags, lay } = this;
    name.style.fontFamily = FONTS[0][1];
    const write = this.add({
      el: name,
      block: b,
      starts: true,
      run: function* (this: Making, who: Other) {
        const r = b.around();
        b.want = { w: r.width, h: r.height };
        name.style.transformOrigin = `${r.left + 6 - name.getBoundingClientRect().left}px 6%`;
        name.style.transform = `scale(${SMALL})`;
        b.open = true;
        yield* frame.call(this, who, b);
        yield* types.call(this, who, all, 2.6, () => lay.call(this, b));
      }.bind(this),
      finish: () => all.forEach((l) => l.classList.add("on")),
    });
    const scales = this.add({
      el: name,
      block: b,
      when: () => this.typed(b) >= 0.5,
      run: function* (this: Making, who: Other) {
        const goal = () => {
          const r = b.around();
          return { x: r.left + b.want.w, y: r.top + b.want.h };
        };
        const set = (done: boolean) =>
          (name.style.transform = done ? "" : `scale(${clamp((who.x.at - b.around().left) / b.want.w, SMALL, 1).toFixed(4)})`);
        yield* drags.call(this, who, b, goal, set);
      }.bind(this),
      finish: () => (name.style.transform = ""),
    });
    this.add({
      el: name,
      block: b,
      when: () => write.state === "done" && scales.state === "done",
      run: function* (this: Making, who: Other) {
        const pop = put.call(this, who, "pop", `<small>Font</small>${FONTS.map(([n, f]) => `<span style='font-family:${f}'>${n}</span>`).join("")}`);
        above.call(this, name, pop, 0.12);
        const rows = [...pop.querySelectorAll("span")];
        yield* picks.call(this, rows.slice(1), (i) => (name.style.fontFamily = FONTS[i + 1][1]), () => lay.call(this, b, who));
      }.bind(this),
      finish: () => (name.style.fontFamily = ""),
    });
    return b;
  }

  private *paint(who: Other, name: HTMLElement): Generator<Step, void> {
    const pop = this.put(who, "pop row", `<small>Fill</small>${swatches(SETS.map((_, i) => swatch(i)))}`);
    this.above(name, pop, 0.4);
    const rows = [...pop.querySelectorAll("span")];
    yield* this.picks(TRIES.map((i) => rows[i]), (i) => {
      this.footer.colours(TRIES[i]);
      this.footer.making!.fill = 1;
    });
  }

  /** A grey rectangle that one blurs and another one colours, until it's a light behind the name. */
  private under(el: HTMLElement) {
    el.classList.remove("done");
    let [left, top, wide, high] = [0, 0, 0, 0];
    const b = this.block(el, [], () => {
      const r = this.el.getBoundingClientRect();
      return new DOMRect(r.left + left, r.top + top, wide, high);
    });
    const { frame, blurs, put, picks, place } = this;
    this.add({
      el,
      block: b,
      starts: true,
      run: function* (this: Making, who: Other) {
        [left, top, wide, high] = [el.offsetLeft, el.offsetTop, el.offsetWidth, el.offsetHeight];
        el.style.cssText = `inset:${top}px auto auto ${left}px;width:0;height:0;filter:none;opacity:0.8;background:${STOCK}`;
        yield* frame.call(this, who, b, (x, y) => {
          el.style.width = `${x * wide}px`;
          el.style.height = `${y * high}px`;
        });
        b.open = true;
        yield* blurs.call(this, who, b);
      }.bind(this),
      finish: () => {
        b.open = true;
        el.classList.add("done");
        const { background } = el.style;
        el.removeAttribute("style");
        if (fills.state !== "done") el.style.background = background;
      },
    });
    const fills = this.add({
      el,
      when: () => b.open,
      run: function* (this: Making, who: Other) {
        const pop = put.call(this, who, "pop row", `<small>Fill</small>${swatches(FILLS)}`);
        const r = b.around();
        place.call(this, pop, r.right - pop.offsetWidth - 18, r.top + 74);
        yield* picks.call(this, [...pop.querySelectorAll("span")].slice(1), (i) => (el.style.background = FILLS[i + 1]));
      }.bind(this),
      finish: () => (el.style.background = ""),
    });
  }

  private *blurs(who: Other, b: Block): Generator<Step, void> {
    const pop = this.put(who, "pop slider", "<small>Blur</small><span><i></i></span><em>0</em>");
    const r = b.around();
    this.place(pop, r.right - pop.offsetWidth - 18, r.top + 18);
    const [bar, value] = [pop.querySelector("span")!, pop.querySelector("em")!];
    const on = (k: number) => () => {
      const at = bar.getBoundingClientRect();
      return { x: at.left + at.width * k, y: at.top + at.height / 2 };
    };
    yield { to: on(0), busy: true, as: "hand", stays: 0.35, within: 6, pace: 0.8 };
    yield {
      to: on(1),
      busy: true,
      holds: true,
      as: "fist",
      stays: 0.3,
      within: 3,
      pace: 2.3,
      each: (t) => {
        const at = bar.getBoundingClientRect();
        const v = t > 0 ? 1 : clamp((who.x.at - at.left) / at.width);
        pop.style.setProperty("--v", String(v));
        value.textContent = String(Math.round(v * BLUR));
        b.el.style.filter = `blur(${(v * BLUR).toFixed(1)}px)`;
      },
    };
  }
}
