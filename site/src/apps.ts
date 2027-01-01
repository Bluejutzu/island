// The pages about apps, and the one after downloading. The island sends people to the page of an app
// once it's connected, and says in the part behind the # which colour it has and whether it may like
// songs. That part never leaves the browser.

import "@fontsource-variable/geist";
import "@fontsource-variable/parkinsans";
import "./style.css";
import "./pages.css";
import { Flow } from "./flow";
import { SETUP } from "./get";
import { Island, type Want } from "./island";
import { calm, clamp } from "./motion";
import { preview } from "./previews";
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

const top = q(".top")!;
const canvas = top.querySelector("canvas")!;
const [flow, colours] = [new Flow(canvas), palette(...top.dataset.colours!.split(" "))];

const stage = q(".live");
const island = stage && new Island();
let want: Want = { view: "rest" };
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
    want = preview(shows, name!, q(".top .name svg")!.outerHTML, colour!);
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
  want = preview(shows!, name, shows === "song" ? icon.outerHTML : icon.innerHTML, colour, i);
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
let zoom = 0;
function frame(now: number) {
  const dt = Math.min(0.05, (now - before) / 1000);
  before = now;
  const size = `${top.offsetWidth} ${top.offsetHeight}`;
  if (seen(top) && (!calm() || size !== drawn)) {
    time += dt;
    drawn = size;
    flow.draw(colours, top.offsetWidth, top.offsetHeight, time, 1, dt);
  }
  if (stage && island && seen(stage)) {
    if (!calm()) played = (played + dt) % SONGS[1].length;
    island.want({ ...want, at: played });
    island.frame(dt);
    // what's small gets closer
    const close = clamp(stage.clientWidth / (want.view === "note" ? 330 : 500), 0.5, want.view === "note" ? 1.7 : 1.3);
    zoom += (close - zoom) * (calm() || !zoom ? 1 : 1 - Math.exp(-9 * dt));
    island.el.style.scale = String(zoom);
  }
  requestAnimationFrame(frame);
}
requestAnimationFrame(frame);
