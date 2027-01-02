// The pages about apps, and the one after downloading. The island sends people to the page of an app
// once it's connected, and says in the part behind the # which colour it has and whether it may like
// songs. That part never leaves the browser.

import "@fontsource-variable/geist";
import "@fontsource-variable/parkinsans";
import { Flow } from "./flow";
import { ON_WINDOWS, SETUP } from "./get";
import { Island } from "./island";
import { calm, clamp } from "./motion";
import { type Scene, preview } from "./previews";
import { Sound } from "./sound";
import { SOFT } from "./walls";
import { SONGS, palette } from "./songs";

const q = <T extends Element = HTMLElement>(s: string) => document.querySelector<T>(s);
const all = <T extends Element = HTMLElement>(s: string) => [...document.querySelectorAll<T>(s)];

const said = new URLSearchParams(location.hash.slice(1));
const tint = said.get("tint");
if (tint && /^[0-9a-f]{6}$/.test(tint)) {
  document.body.style.setProperty("--tint", `#${tint}`);
  all("[data-likes]").forEach((e) => (e.hidden = e.dataset.likes !== String(said.has("likes"))));
}
if (said.has("get")) {
  // only once, not again with each reload
  history.replaceState(null, "", "#done");
  location.href = SETUP;
}

// a browser doesn't say whether there was an island to open
const open = q(".open");
if (open) {
  open.hidden = !ON_WINDOWS;
  open.querySelector("a")!.addEventListener("click", () => setTimeout(() => (open.querySelector("span")!.hidden = false), 1500));
}

const WHO = ["🐧", "🦊", "🐸", "🤖", "👾", "👻", "🐙", "🦖", "🐼", "🦝", "🐢", "🦉", "🐝", "🦄", "🐳", "🧙"];
const who = q(".who");
if (who) who.textContent = WHO[Math.floor(Math.random() * WHO.length)];

const top = q(".top")!;
const canvas = top.querySelector("canvas")!;
const [flow, colours] = [new Flow(canvas), palette(...top.dataset.colours!.split(" "))];

const player = q(".sound > div");
const sound = player && new Sound(player);
const bars = all(".beat i");
const heights = bars.map(() => 0.14);
function dance(dt: number) {
  bars.forEach((e, i) => {
    const to = 0.14 + 0.86 * sound!.high(i);
    // up fast and down slowly, as on the island
    heights[i] += (to - heights[i]) * (1 - Math.exp(-dt / (to > heights[i] ? 0.05 : 0.2)));
    e.style.transform = `scaleY(${heights[i].toFixed(3)})`;
  });
}

const stage = q(".live");
const island = stage && new Island();
let scenes: Scene[] = [{ want: { view: "rest" }, lasts: Infinity }];
let [scene, since] = [0, 0];
const play = (all: Scene[]) => ([scenes, scene, since] = [all, 0, 0]);
if (stage && island) {
  stage.style.setProperty("--soft", `url("${SOFT[2]}")`);
  stage.firstElementChild!.append(island.el);
}
/** How much of it is over, as the song goes on. */
let played = 42;

const steps = all<HTMLButtonElement>(".try li:not([hidden]) button");
const shot = q(".shot");
function step(s: HTMLButtonElement) {
  steps.forEach((o) => o.setAttribute("aria-pressed", String(o === s)));
  const { shows } = s.dataset;
  q(".frame")!.classList.toggle("lives", !!shows);
  if (shows) {
    const { name, colour } = q(".try")!.dataset;
    play(preview(shows, name!, q(".top .name svg")!.outerHTML, colour!));
    stage!.classList.toggle("typed", shows === "keys");
  } else if (shot) {
    // the ring fades where it was if there's no other place for it
    for (const name of ["--x", "--y", "--z", "--u", "--v"]) {
      const value = s.style.getPropertyValue(name);
      if (value) shot.style.setProperty(name, value);
    }
    shot.classList.toggle("spots", "spot" in s.dataset);
  }
}
steps.forEach((s) => (s.onclick = () => step(s)));
if (steps.length) step(steps[0]);

// point at an app, and the island turns into what it would show
const apps = all<HTMLElement>(".goes .apps [data-shows]");
let on = -1;
function pick(i: number) {
  if (i === on) return;
  on = i;
  const e = apps[i];
  apps.forEach((o) => o.classList.toggle("on", o === e));
  const icon = e.querySelector(".icon")!;
  const { shows, name = "", colour = "" } = e.dataset;
  play(preview(shows!, name, shows === "song" ? icon.outerHTML : icon.innerHTML, colour, i));
}
// until someone does, those with a page take turns, as there's nothing to point with on a phone
const turns = setInterval(() => !calm() && !document.hidden && pick((on + 1) % apps.length), 3600);
const choose = (i: number) => {
  clearInterval(turns);
  pick(i);
};
apps.forEach((e, i) => {
  e.addEventListener("pointerenter", (p) => p.pointerType === "mouse" && choose(i));
  e.addEventListener("focus", () => choose(i));
  e.addEventListener("click", () => choose(i));
});
if (apps.length) pick(0);
if (!apps.length || apps[0].tagName !== "A") clearInterval(turns);

const seen = (e: Element) => {
  const r = e.getBoundingClientRect();
  return r.bottom > 0 && r.top < innerHeight && r.width > 0;
};
let [before, time] = [performance.now(), 40];
let drawn = "";
let [zoom, aside] = [0, 0];
function frame(now: number) {
  const dt = Math.min(0.05, (now - before) / 1000);
  before = now;
  const size = `${top.offsetWidth} ${top.offsetHeight}`;
  if (seen(top) && (!calm() || size !== drawn)) {
    time += dt;
    drawn = size;
    flow.draw(colours, top.offsetWidth, top.offsetHeight, time, 1, dt);
  }
  sound?.frame(dt, !seen(top));
  if (!calm() && seen(top)) dance(dt);
  if (stage && island && seen(stage)) {
    if (!calm()) played = (played + dt) % SONGS[1].length;
    since += dt;
    if (since > scenes[scene].lasts) [scene, since] = [(scene + 1) % scenes.length, 0];
    const { want, pressed } = calm() ? scenes[scenes.length - 1] : scenes[scene];
    stage.classList.toggle("pressed", !!pressed);
    island.want({ ...want, at: played });
    island.frame(dt);
    // what's small gets closer
    const small = want.view === "note" || want.view === "song";
    const close = clamp(stage.clientWidth / (scenes.some((s) => s.want.side) ? 500 : want.view === "note" ? Math.max(330, island.noted + 50) : small ? 330 : 500), 0.5, small ? 1.7 : 1.3);
    const soon = calm() || !zoom ? 1 : 1 - Math.exp(-9 * dt);
    zoom += (close - zoom) * soon;
    // both in the middle, if there are two
    aside += ((want.side ? -80 : 0) - aside) * soon;
    island.el.style.scale = String(zoom);
    island.el.style.translate = `${aside * zoom}px 0`;
  }
  requestAnimationFrame(frame);
}
requestAnimationFrame(frame);
