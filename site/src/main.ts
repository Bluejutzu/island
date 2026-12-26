import "@fontsource-variable/geist";
import "@fontsource-variable/parkinsans";
import "./style.css";
import { Desktop } from "./desktop";
import { css } from "./flow";
import { Footer } from "./footer";
import { Island, ON_WINDOWS } from "./island";
import { Spring, calm, clamp, mix, part } from "./motion";
import { LONG, SHOTS, WHEEL, take } from "./story";
import { SOFT } from "./walls";

const q = <T extends Element = HTMLElement>(s: string) => document.querySelector<T>(s)!;

// the wallpaper was picked before anything was drawn, see index.html
const wall = +document.documentElement.dataset.wall!;
document.documentElement.style.setProperty("--soft", `url("${SOFT[wall]}")`);

const [trip, stage, monitor, hand] = [q(".trip"), q(".stage"), q(".monitor"), q(".hand")];
const island = new Island();
q(".hangs").append(island.el);
const desktop = new Desktop(q(".screen"), island);
trip.style.height = `${(LONG + 1) * 100}svh`;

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

// the camera follows the scrolling with a little weight
const scrolled = new Spring(scrollY / stage.clientHeight);
const fits = new Spring(1);
const SMALL = ["away", "rest", "song", "timer", "note"];
let size = { w: stage.clientWidth, h: stage.clientHeight };
addEventListener("resize", () => (size = { w: stage.clientWidth, h: stage.clientHeight }));

function travel(dt: number) {
  const { w, h } = size;
  scrolled.to = clamp(scrollY / h, 0, LONG + 1);
  if (calm() || Math.abs(scrolled.to - scrolled.at) > 6) scrolled.jump();
  scrolled.step(dt, 0, 0.36, 0.0005);
  const at = scrolled.at;
  const narrow = w < 860;
  const t = take(at, narrow);
  const c = t.camera;

  const live = at < 0.05;
  if (live !== desktop.live) {
    if (live) desktop.back();
    else desktop.leave();
    stage.classList.toggle("live", live);
    island.el.classList.toggle("live", live);
    q(".screen").inert = !live;
  }
  const away = part(at, 0, 1.1);
  const own = desktop.want(dt, fits.at, away);
  // it's running once you've stepped back, whether you opened it or not
  const story = at > 0.45;
  const want = story ? t.want : own;
  island.want(want);

  // never wider than there's room for, and smaller in a low window
  const wide = own.view === "large" ? 806 : SMALL.includes(own.view) ? (own.side ? 440 : 310) : 486;
  fits.to = Math.min(1, (w - 14) / wide);
  fits.step(dt, 0, 0.4, 0.001);
  const low = mix(1, Math.min(1, h / 760), c.dark);
  const first = c.wide ? Math.min(c.zoom * low, (w * (narrow ? 0.98 : 0.94)) / c.wide) : 1;
  const zoom = t.index === 0 ? mix(fits.at, c.zoom, part(1 - c.zoom, 0, 1 - SHOTS[0].camera.zoom)) : first;
  const [x, y] = [c.x * w, c.y * h];
  // up close, the screen always goes further than you can see
  const covers = t.index > 1 ? (2.1 * Math.max(x, w - x)) / w : 0;
  const scale = t.index === 0 ? c.zoom : Math.max(zoom, c.zoom * 0.8, covers);
  monitor.style.transform = `translate3d(${x - w / 2}px, ${y}px, 0) scale(${scale})`;
  q(".hangs").style.transform = `translate(${x}px, ${y}px) scale(${zoom})`;
  stage.style.setProperty("--x", `${x}px`);
  stage.style.setProperty("--y", `${y}px`);
  stage.style.setProperty("--dark", c.dark.toFixed(3));
  stage.style.setProperty("--away", away.toFixed(3));
  const lit = story && want.song && c.dark > 0.3;
  island.palette.forEach((p, i) => stage.style.setProperty(`--c${i}`, css(p)));
  stage.classList.toggle("sings", !!lit);

  hand.style.opacity = String(t.hand?.seen ?? 0);
  if (t.hand) {
    const s = clamp(zoom / 1.9, 0.8, 1.3) * (t.hand.down ? 0.86 : 1);
    hand.style.transform = `translate(${x + t.hand.x * zoom}px, ${y + t.hand.y * zoom}px) scale(${s})`;
  }

  for (const [name, el] of says) {
    const on = name === t.name && t.p > (t.index ? 0.1 : 0.42) && t.p < 0.965;
    if (on !== el.classList.contains("on")) el.classList.toggle("on", on);
  }
  if (t.name === "wheel") {
    const i = Math.floor(t.wheel);
    wheel.at.to = i;
    wheel.at.step(dt, 0.12, 0.4, 0.002);
    wheel.el.style.setProperty("--at", wheel.at.at.toFixed(3));
    wheel.items.forEach((e, k) => (e.dataset.far = k < i ? "past" : String(Math.min(3, k - i))));
  }
  q(".down").classList.toggle("on", live && scrollY < 4 && (desktop.launched || performance.now() > 9000));
  island.frame(dt);
}

// the end: one last look at the top of a screen
const last = new Island();
q(".close-up .edge").append(last.el);
last.el.classList.add("live");
let got = false;
let over = false;
last.el.addEventListener("pointerenter", () => (over = true));
last.el.addEventListener("pointerleave", () => (over = false));
last.on = (act) => act === "get" && (got = true);
last.el.addEventListener("click", (e) => {
  if (ON_WINDOWS || !(e.target as Element).closest("[data-act=get]")) return;
  // the installer is no use here, the link is
  e.preventDefault();
  const url = location.origin;
  if (navigator.share) navigator.share({ title: "Island for Windows", url }).catch(() => {});
  else void navigator.clipboard?.writeText(url);
});

const footer = new Footer(q(".rising"));

const seen = new Map<Element, boolean>();
const watch = new IntersectionObserver((all) => all.forEach((e) => seen.set(e.target, e.isIntersecting)));
for (const s of [".trip", ".close-up", ".rising"]) watch.observe(q(s));

const arrives = new IntersectionObserver(
  (all) => all.forEach((e) => e.isIntersecting && e.target.classList.add("on")),
  { threshold: 0.35 },
);
document.querySelectorAll(".arrives").forEach((e) => arrives.observe(e));

function finish(dt: number) {
  const r = q(".close-up").getBoundingClientRect();
  const near = part(r.top, size.h * 0.9, size.h * 0.35);
  last.want({ view: near >= 1 ? "install" : "rest", near, over, got, playing: true });
  const k = Math.min(2, (size.w * 0.94) / 486, (size.h * 0.52) / 190);
  q(".close-up .edge").style.transform = `scale(${k})`;
  last.frame(dt);
}

// pictures can be dragged along
const strip = q(".strip");
strip.addEventListener("pointerdown", (e) => {
  if (e.pointerType !== "mouse" || e.button) return;
  const [from, was] = [e.clientX, strip.scrollLeft];
  const go = (e: PointerEvent) => {
    strip.classList.add("held");
    strip.scrollLeft = was + from - e.clientX;
  };
  addEventListener("pointermove", go);
  addEventListener(
    "pointerup",
    () => {
      removeEventListener("pointermove", go);
      strip.classList.remove("held");
    },
    { once: true },
  );
});

function all(dt: number) {
  if (seen.get(trip) ?? true) travel(dt);
  if (seen.get(q(".close-up"))) finish(dt);
  if (seen.get(q(".rising"))) footer.frame(dt);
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
stage.classList.add("live");
island.el.classList.add("live");
requestAnimationFrame(frame);
