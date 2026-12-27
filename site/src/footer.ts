// The name at the very bottom. It fills up with the colours of a song as you scroll, and its
// `and` climbs, each letter a step higher than the one before.

import { css, type Colour } from "./flow";
import { Spring, calm, clamp, mix, part, smooth } from "./motion";
import { OWN, SONGS } from "./songs";

// without the darkest of each, which would be lost on black
const SETS = [OWN, ...SONGS.map((s) => s.palette)].map((p) => p.slice(0, 3));
/** Seconds each set of colours stays. */
const STAYS = 5;
/** How many steps each letter climbs. */
const CLIMBS = [0, 0, 0, 1, 2, 3];

export class Footer {
  private letters: { el: HTMLElement; up: Spring; fill: Spring }[];
  private pointer = { x: -9999, y: -9999 };
  private time = 0;

  constructor(private el: HTMLElement) {
    const word = el.textContent!.trim();
    el.setAttribute("aria-label", word);
    el.innerHTML = [...word].map((c) => `<span aria-hidden="true">${c}</span>`).join("");
    this.letters = [...el.children].map((e) => ({
      el: e as HTMLElement,
      up: new Spring(0),
      fill: new Spring(0),
    }));
    addEventListener("pointermove", (e) => {
      if (e.pointerType === "mouse") this.pointer = { x: e.clientX, y: e.clientY };
    });
  }

  frame(dt: number) {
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

    this.letters.forEach(({ el, up, fill }, i) => {
      const mid = box.left + el.offsetLeft + el.offsetWidth / 2;
      const by = Math.hypot(this.pointer.x - mid, (this.pointer.y - box.top - box.height / 2) * 0.8);
      const near = still ? 0 : clamp(1 - by / (box.height * 0.8)) ** 2;
      // each one waits for the one before
      const mine = part(p, (i / n) * 0.45, 0.55 + (i / n) * 0.45);
      up.to = CLIMBS[i] ? step * (CLIMBS[i] * mine + near) : 0;
      fill.to = Math.max(mine, near);
      if (still) up.jump(), fill.jump();
      up.step(dt, 0.35, 0.5);
      fill.step(dt, 0, 0.45, 0.001);
      el.style.transform = `translateY(${-up.at.toFixed(2)}px)`;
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
