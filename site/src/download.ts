// The page to send someone to who only wants the program. Its button has the colours of a song, in
// the blue of Windows, and they run in from the left as the installer arrives.

import "@fontsource-variable/geist";
import "@fontsource-variable/parkinsans";
import "./style.css";
import "./pages.css";
import { Flow } from "./flow";
import { icon } from "./icons";
import { ON_WINDOWS, Setup, mega, plain, send } from "./get";
import { Spring, calm, clamp, mix } from "./motion";
import { type Release, html, releases, words } from "./releases";
import { WINDOWS } from "./songs";

const q = <T extends Element = HTMLElement>(s: string) => document.querySelector<T>(s)!;

const button = q<HTMLAnchorElement>(".plays");
const heading = q("h1");
const [title, small, after] = [q(".plays b"), q(".plays small"), q(".after")];
const own = q<HTMLCanvasElement>(".plays canvas");
const shine = q<HTMLCanvasElement>(".shine");
const flow = new Flow(own);
q(".end").innerHTML = icon("download", 26) + icon("tick", 22) + "<em></em>";

if (!ON_WINDOWS) {
  title.textContent = "Send it to your PC";
  after.textContent = "Island is a program for Windows. Open the link on your PC, and it installs from there.";
}

const setup = new Setup(() => {
  button.dataset.got = setup.got;
  if (setup.got === "loading") {
    title.textContent = "Downloading";
    small.textContent = setup.size ? `${mega(setup.bytes)} of ${mega(setup.size)} MB` : "Asking for the newest one";
    q(".end em").textContent = `${Math.floor(setup.part * 100)}%`;
  } else {
    title.textContent = "It’s in your downloads";
    small.textContent = "Click to get it again";
    after.innerHTML =
      "Open <em>Island-Setup.exe</em>. If Windows warns you, click <em>More info</em>, then <em>Run anyway</em>.";
  }
});
button.addEventListener("click", async (e) => {
  if (!plain(e)) return;
  e.preventDefault();
  if (ON_WINDOWS) return void setup.get();
  await send();
  if (!navigator.share) title.textContent = "Link copied";
});

// how much of the button and the wall behind it is lit
const full = new Spring(1);
// come close, and the light swells out of the button and leans towards you
const [glow, x, y] = [new Spring(0), new Spring(0), new Spring(0)];
const lean = (e: PointerEvent) => {
  if (e.pointerType !== "mouse") return;
  const r = button.getBoundingClientRect();
  glow.to = 1;
  if (calm()) return;
  x.to = e.clientX - r.left - r.width / 2;
  y.to = e.clientY - r.top - r.height / 2;
};
const leave = () => (glow.to = x.to = y.to = 0);
button.addEventListener("pointermove", lean);
button.addEventListener("pointerleave", leave);
button.addEventListener("focus", () => button.matches(":focus-visible") && (glow.to = 1));
button.addEventListener("blur", leave);
let [before, time] = [performance.now(), 40];
function frame(now: number) {
  const dt = Math.min(0.05, (now - before) / 1000);
  before = now;
  if (!calm()) time += dt * (1 + 3 * glow.at);
  full.to = setup.got === "loading" ? setup.part : 1;
  if (calm()) [full, glow, x, y].forEach((s) => s.jump());
  full.step(dt, 0, 0.45, 0.001);
  glow.step(dt, 0.15, 0.9, 0.001);
  x.step(dt, 0, 0.7, 0.05);
  y.step(dt, 0, 0.7, 0.05);
  shine.style.transform = `translate(${x.at * 0.55}px, ${y.at * 1.1}px) scale(${mix(1.45, 1.95, glow.at)}, ${mix(2.5, 4.4, glow.at)})`;
  shine.style.opacity = String(mix(0.75, 1, glow.at));
  button.style.setProperty("--part", full.at.toFixed(4));
  heading.style.setProperty("--glow", clamp(glow.at).toFixed(3));
  heading.style.setProperty("--from", `calc(${(20 + 30 * full.at).toFixed(1)}% + ${(x.at * 0.8).toFixed(1)}px)`);
  flow.draw(WINDOWS, button.offsetWidth, button.offsetHeight, time, 1, dt);
  // the light it throws on the wall behind it
  if (shine.width !== own.width || shine.height !== own.height) [shine.width, shine.height] = [own.width, own.height];
  const g = shine.getContext("2d")!;
  g.clearRect(0, 0, own.width, own.height);
  const lit = Math.round(own.width * full.at);
  if (lit > 0) g.drawImage(own, 0, 0, lit, own.height, 0, 0, lit, own.height);
  requestAnimationFrame(frame);
}
requestAnimationFrame(frame);

const FIRST = 5;
const change = (c: Release["changes"][number]) => `<li>${c.kind && `<small class="${html(c.kind.toLowerCase())}">${html(c.kind)}</small>`}<h3>${html(c.title)}</h3>${c.text && `<p>${html(c.text)}</p>`}</li>`;

function news(v: Release) {
  document.title = `Get the latest version of Island, ${v.tag}`;
  const version = v.tag.replace(/^v/, "");
  if (setup.got === "no" && v.size) small.textContent = `Windows 10 and 11, ${mega(v.size)} MB`;
  q(".newest").innerHTML = `<b>${html(v.tag)}</b> from ${v.day}`;
  if (!v.changes.length) return;
  q(".news h2").textContent = `New in ${version}`;
  const list = q(".news ul");
  list.innerHTML = v.changes.map(change).join("");
  const more = [...list.children].slice(FIRST) as HTMLElement[];
  const rest = q<HTMLButtonElement>(".news button");
  rest.hidden = !more.length;
  const show = (all: boolean) => {
    more.forEach((e) => (e.hidden = !all));
    rest.textContent = all ? "Show less" : `Show ${more.length} more`;
    rest.ariaExpanded = String(all);
  };
  show(false);
  rest.onclick = () => {
    const less = !more[0].hidden;
    show(!less);
    // the button would be gone far below otherwise
    if (less) rest.scrollIntoView({ block: "center" });
  };
  q(".news").hidden = false;
}

function older(all: Release[]) {
  if (!all.length) return;
  const field = q<HTMLInputElement>(".older input");
  const known = all.map((v) => ({ v, words: words(v) }));
  const show = () => {
    const asked = field.value.toLowerCase().split(/\s+/).filter(Boolean);
    const hits = known.filter((k) => asked.every((a) => k.words.includes(a)));
    q(".older ul").innerHTML = hits
      .map(({ v }) => {
        // what was looked for comes first
        const titles = v.changes.map((c) => c.title).filter(Boolean);
        const found = titles.filter((t) => asked.some((a) => t.toLowerCase().includes(a)));
        const say = [...new Set([...found, ...titles])].slice(0, 3).join(" · ");
        return `<li><a href="${v.url}"><b>${html(v.tag)}</b><span>${html(say)}</span><time>${v.day}</time></a></li>`;
      })
      .join("");
    q(".older .none").hidden = !!hits.length;
  };
  field.oninput = show;
  show();
  q(".older").hidden = false;
}

releases()
  .then(([latest, ...others]) => {
    if (latest) news(latest);
    older(others);
  })
  // the button works without any of it
  .catch(() => (q(".instead").hidden = false));
