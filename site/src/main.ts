import "@fontsource-variable/geist";
import "@fontsource-variable/parkinsans";
import "./style.css";
import { furnish } from "./desktop";
import { Crowd } from "./crowd";
import { css } from "./flow";
import { Footer } from "./footer";
import { ON_WINDOWS, Setup, plain, send } from "./get";
import { Island } from "./island";
import { Spring, calm, clamp, fade, mix, part } from "./motion";
import { Scroll } from "./scroll";
import { Show } from "./show";
import { SHOTS, STOPS, Story, WHEEL } from "./story";
import { SOFT, WALLS } from "./walls";

const q = <T extends Element = HTMLElement>(s: string) => document.querySelector<T>(s)!;

// the wallpaper was picked before anything was drawn, see index.html
const wall = +document.documentElement.dataset.wall!;
document.documentElement.style.setProperty("--soft", `url("${SOFT[wall]}")`);
q<HTMLAnchorElement>(".by").textContent = WALLS[wall].by;
q<HTMLAnchorElement>(".by").href = WALLS[wall].url;

const [trip, stage, monitor, hand] = [q(".trip"), q(".stage"), q(".monitor"), q(".hand")];
const island = new Island();
q(".hangs").append(island.el);
furnish(q(".screen"));

// headings arrive letter by letter, words stay whole
for (const h of document.querySelectorAll<HTMLElement>("[data-rise]")) {
  const text = h.textContent!.trim();
  let n = 0;
  h.setAttribute("aria-label", text);
  h.innerHTML = text
    .split(/\s+/)
    .map((w) => `<span aria-hidden="true">${[...w].map((c) => `<i style="--n:${n++}">${c}</i>`).join("")}</span>`)
    .join(" ");
}

q(".wheel ul").innerHTML = WHEEL.map(([w]) => `<li>${w}</li>`).join("");
const wheel = { el: q(".wheel ul"), items: [...document.querySelectorAll<HTMLElement>(".wheel li")], at: new Spring(0) };
const says = new Map([...document.querySelectorAll<HTMLElement>("[data-shot]")].map((e) => [e.dataset.shot!, e]));

const story = new Story();
const show = new Show(q(".show"));
// the short ones may go by quickly, the others want to be seen
const scroll = new Scroll(trip, stage, STOPS.length, (i) => (STOPS[i].shot.stops ? 240 : 520));

// a way to anywhere, and a look at how much there is
const ticks = SHOTS.map((s) => {
  const b = document.createElement("button");
  b.type = "button";
  b.ariaLabel = says.get(s.name)!.querySelector("h2, p")!.textContent!.trim();
  b.onclick = () => scroll.go(STOPS.findIndex((stop) => stop.shot === s));
  q(".ticks").append(b);
  return b;
});

let size = { w: stage.clientWidth, h: stage.clientHeight };
addEventListener("resize", () => (size = { w: stage.clientWidth, h: stage.clientHeight }));
let first = true;
/** Someone went on from where the page opens. */
let moved = false;

function travel(dt: number) {
  const { w, h } = size;
  const narrow = w < 860;
  const before = story.shot;
  story.step(dt, scroll.at, narrow, first);
  // the camera doesn't travel then, so the next shot fades in
  if (calm() && story.shot !== before) fade(stage);
  first = false;
  moved ||= scroll.at > 0;
  const c = story.camera;
  const room = clamp(story.room.at);
  const want = story.want;
  island.want(want);

  // never wider than there's room for, and smaller in a low window
  const low = mix(1, Math.min(1, h / 760), c.dark);
  const zoom = Math.min(c.zoom * low, (w * (narrow ? 0.98 : 0.94)) / c.wide);
  const [x, y] = [c.x * w, c.y * h];
  // up close, the screen always goes further than you can see
  const covers = ((2.1 * Math.max(x, w - x)) / w) * part(c.dark, 0.3, 1);
  const scale = Math.max(mix(c.zoom, zoom, part(c.dark, 0, 0.5)), c.zoom * 0.8, covers);
  monitor.style.transform = `translate3d(${x - w / 2}px, ${y}px, 0) scale(${scale})`;
  q(".hangs").style.transform = `translate(${x}px, ${y}px) scale(${zoom})`;
  stage.style.setProperty("--x", `${x}px`);
  stage.style.setProperty("--y", `${y}px`);
  stage.style.setProperty("--dark", c.dark.toFixed(3));
  stage.style.setProperty("--room", room.toFixed(3));
  const lit = want.song && c.dark > 0.3;
  island.palette.forEach((p, i) => stage.style.setProperty(`--c${i}`, css(p)));
  stage.classList.toggle("sings", !!lit);

  const { hand: at } = story;
  hand.style.opacity = String(at.seen);
  const s = clamp(zoom / 1.9, 0.8, 1.3) * (at.down ? 0.86 : 1);
  hand.style.transform = `translate(${x + at.x * zoom}px, ${y + at.y * zoom}px) scale(${s})`;

  const { name } = story.shot;
  for (const [shot, el] of says) {
    // the words wait until the camera is nearly there, which it is when the page opens
    const far = shot === "real" || (shot === "room" && moved);
    const on = shot === name && (story.here > (far ? 0.7 : 0.22) || story.stop > 0);
    if (on !== el.classList.contains("on")) el.classList.toggle("on", on);
  }
  if (name === "wheel") {
    wheel.at.to = story.stop;
    if (calm()) wheel.at.jump();
    wheel.at.step(dt, 0.12, 0.4, 0.002);
    wheel.el.style.setProperty("--at", wheel.at.at.toFixed(3));
    wheel.items.forEach((e, k) => (e.dataset.far = k < story.stop ? "past" : String(Math.min(3, k - story.stop))));
  }
  ticks.forEach((b, i) => b.classList.toggle("on", SHOTS[i].name === name));
  if (scroll.at > STOPS.length - 13) show.load();
  show.frame(dt, name === "real", room, w, h);
  const opens = !scroll.at && scrollY < 4;
  q(".down").classList.toggle("on", opens && story.here > 1.6);
  q(".corners").classList.toggle("on", opens);
  island.frame(dt);
}
// the end: one last look at the top of a screen
const last = new Island();
q(".close-up .edge").append(last.el);
let over = false;
last.el.addEventListener("pointerenter", () => (over = true));
last.el.addEventListener("pointerleave", () => (over = false));
const setup = new Setup();
let sent = false;
last.el.addEventListener("click", (e) => {
  if (!(e.target as Element).closest("[data-act=get]") || !plain(e)) return;
  e.preventDefault();
  if (ON_WINDOWS) return void setup.get();
  sent = true;
  void send();
});

const footer = new Footer(q(".rising"));
/** Whether the footer is made while you watch, which you can turn off down there. */
const builds = () => {
  try {
    return localStorage.getItem("building") !== "off";
  } catch {
    return true;
  }
};
// a phone has no pointer, so nobody else has one there either, and with less motion it's just a footer
const crowd =
  matchMedia("(hover: hover) and (pointer: fine)").matches && !calm() ? new Crowd(q(".close-up"), q(".close-up [data-act=get]"), footer, builds()) : null;
if (crowd) {
  const b = document.createElement("button");
  b.type = "button";
  b.className = "builds";
  b.role = "switch";
  b.ariaLabel = "Building animation";
  const say = (on: boolean) => {
    b.ariaChecked = String(on);
    b.innerHTML = `Building animation <b>${on ? "on" : "off"}</b>`;
  };
  say(builds());
  b.onclick = () => {
    const on = b.ariaChecked !== "true";
    say(on);
    crowd.build(on);
    try {
      localStorage.setItem("building", on ? "on" : "off");
    } catch {}
  };
  q("body > footer").append(b);
}

const seen = new Map<Element, boolean>();
const watch = new IntersectionObserver((all) => all.forEach((e) => seen.set(e.target, e.isIntersecting)));
for (const s of [".trip", ".close-up", "footer", ".rising"]) watch.observe(q(s));

function finish(dt: number) {
  const r = q(".close-up").getBoundingClientRect();
  const near = calm() ? 1 : part(r.top, size.h * 0.9, size.h * 0.35);
  last.want({ view: near >= 1 ? "install" : "rest", near, over, setup, sent });
  // the noise comes in on the way there
  q(".scene").style.setProperty("--dark", String(calm() ? 1 : part(r.top, size.h * 0.8, 0)));
  const k = Math.min(2, (size.w * 0.94) / 486, (size.h * 0.52) / 190);
  q(".close-up .edge").style.transform = `scale(${k})`;
  last.frame(dt);
}

function all(dt: number) {
  scroll.frame(dt);
  if (seen.get(trip) ?? true) travel(dt);
  if (seen.get(q(".close-up"))) finish(dt);
  if (seen.get(q(".rising"))) footer.frame(dt);
  if (seen.get(q(".close-up")) || seen.get(q("footer")) || crowd?.about) crowd?.frame(dt);
}

let before = performance.now();
function frame(now: number) {
  all(Math.min(0.05, (now - before) / 1000));
  before = now;
  requestAnimationFrame(frame);
}
// to look at it where the browser draws no frames
if (import.meta.env.DEV)
  Object.assign(window, { run: (s: number) => { for (; s > 0; s -= 1 / 60) all(1 / 60); } });
requestAnimationFrame(frame);
