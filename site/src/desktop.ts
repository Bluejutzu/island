// The PC you start on: its icons, windows and taskbar, and what the island there does while
// you're the one using it.

import { css } from "./flow";
import { icon } from "./icons";
import { AMBER, type Chat, type Island, type Note, type Shelved, TABS, type Tab, type Want } from "./island";
import { calm, clamp } from "./motion";
import { SONGS, type Song, clock } from "./songs";
import { Sound } from "./sound";
import { answer, span, timerOf } from "./sums";

type App = "island" | "harp" | "terminal" | "try" | "bin" | "photo" | "pdf";
type Act = "song" | "timer" | "chat";

const svg = (body: string) => `<svg viewBox="0 0 48 48" aria-hidden="true">${body}</svg>`;
const SUNSET = `url("data:image/svg+xml,${encodeURIComponent(
  '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 400 260" preserveAspectRatio="xMidYMid slice"><defs><linearGradient id="a" x2="0" y2="1"><stop stop-color="#5b7fc7"/><stop offset=".55" stop-color="#f7b08a"/><stop offset="1" stop-color="#ffd9a8"/></linearGradient></defs><path fill="url(#a)" d="M0 0h400v170H0z"/><circle cx="270" cy="140" r="24" fill="#fff4d6"/><path fill="#2c6f86" d="M0 165h400v60H0z"/><path fill="#7fb8bd" d="M0 215q60-14 130 0t150 0 120-2v20H0z"/><path fill="#ecc99a" d="M0 226q90-16 180 0t220-4v40H0z"/></svg>',
)}") center/cover`;

const LOOKS: Record<App, [string, string]> = {
  bin: [
    "Recycle Bin",
    svg(
      '<path d="M10 13h28l-3 29a3 3 0 0 1-3 2.6H16A3 3 0 0 1 13 42z" fill="#dfeaf3" fill-opacity=".92"/><path d="M8.500 10.500h31v4h-31z" fill="#b9cddd" /><path d="m19 24 5-6 5 6m-10 9h10M24 18v15" fill="none" stroke="#2f7fd1" stroke-width="2.600" stroke-linecap="round" stroke-linejoin="round"/>',
    ),
  ],
  harp: [
    "Harp",
    svg(
      '<rect x="3" y="3" width="42" height="42" rx="11" fill="#1f4f4a"/><path d="M14 11v26M14 11c5 9 16 4 21 11-2 9-11 13-21 15" fill="none" stroke="#f3e2c0" stroke-width="3" stroke-linejoin="round" stroke-linecap="round"/><path d="M19.500 17v17M25 18.500V31M30 20v7" stroke="#8fd6bd" stroke-width="1.800" stroke-linecap="round"/>',
    ),
  ],
  terminal: [
    "Terminal",
    svg(
      '<rect x="3" y="6" width="42" height="36" rx="6" fill="#24262b"/><path d="M3 12a6 6 0 0 1 6-6h30a6 6 0 0 1 6 6v2H3z" fill="#565b66"/><path d="m12 22 6 5-6 5M22 33h11" fill="none" stroke="#fff" stroke-width="2.800" stroke-linecap="round" stroke-linejoin="round"/>',
    ),
  ],
  try: [
    "Things to try.txt",
    svg(
      '<path d="M10 4h20l9 9v28a3 3 0 0 1-3 3H10a3 3 0 0 1-3-3V7a3 3 0 0 1 3-3z" fill="#f8fafc"/><path d="M30 4v6a3 3 0 0 0 3 3h6z" fill="#c3d2e0"/><path d="M13 20h20M13 26h20M13 32h13" stroke="#5a92c9" stroke-width="2.200" stroke-linecap="round"/>',
    ),
  ],
  photo: ["beach.webp", `<b class="shot" style='background:${SUNSET}'></b>`],
  pdf: [
    "Invoice.pdf",
    svg(
      '<path d="M10 4h20l9 9v28a3 3 0 0 1-3 3H10a3 3 0 0 1-3-3V7a3 3 0 0 1 3-3z" fill="#f8fafc"/><path d="M30 4v6a3 3 0 0 0 3 3h6z" fill="#d7dbe2"/><rect x="3" y="24" width="27" height="13" rx="3" fill="#d9403a"/><path d="M8 34v-7h2.500a2 2 0 0 1 0 4H8m7 3v-7h1.500a3.500 3.500 0 0 1 0 7zm8 0v-7h4m-4 3.500h3" fill="none" stroke="#fff" stroke-width="1.500"/>',
    ),
  ],
  island: ["Island.exe", `<img src="/icon.svg" alt="">`],
};

const TODO: [string, string, App | "quick" | ""][] = [
  ["open", "Move to the top of the screen and click the island", ""],
  ["play", "Play a song in Harp", "harp"],
  ["timer", "Start a timer while it plays", "terminal"],
  ["drop", "Drop beach.webp on the island", ""],
  ["claude", "Type claude in the Terminal", "terminal"],
  ["quick", "Press Ctrl + K and type 12*8", "quick"],
  ["throw", "In the way? Take its lower edge and throw it up", ""],
];

const BIN = ["navbar.html", "cookie-banner.js", "trusted-by.svg", "purple-gradient.css", "newsletter-popup.js"];

export class Desktop {
  /** You're on it, rather than looking at it from the room. */
  live = true;
  launched = false;
  sound = new Sound();

  private open: Tab | null = null;
  private big = false;
  private hello = false;
  private song: Song | null = null;
  private playing = false;
  private at = 0;
  private pausedFor = 0;
  private shuffle = false;
  private repeat = false;
  private volume = 0.5;
  private muted = false;
  private light = 1;
  private mic = true;
  private awake = false;
  private timer: Want["timer"] = null;
  private rang = false;
  private chat: Chat | null = null;
  private asked: { title: string; detail: string; answers: string[]; claude?: boolean; then: (i: number) => void } | null = null;
  private notes: { note: Note; left: number }[] = [];
  private files: Shelved[] = [];
  private quick: Want["quick"] = null;
  private picked: Act = "song";
  private floating = false;
  private dropping = false;
  private push: number | undefined;
  private thrown: number | null = null;
  private handle = false;
  private near = 0;
  private over = false;
  private tabs = false;
  private left = 0;
  private rests = 0;
  private lower = 0;
  private pointer = { x: -999, y: -999, mouse: true };
  private dragged = 0;
  private front = 10;
  private windows = new Map<App, HTMLElement>();
  private scale = 1;
  private jobs: { left: number; then: () => void }[] = [];

  constructor(
    private el: HTMLElement,
    private island: Island,
  ) {
    this.build();
    island.on = (act, value) => this.act(act, value);
    island.hears = (n) => (this.playing && this.live ? this.sound.heights(n) : null);
    addEventListener("pointermove", (e) => this.moved(e));
    addEventListener("pointerdown", (e) => this.pressed(e));
    document.addEventListener("pointerleave", () => (this.pointer.y = -999));
    addEventListener("keydown", (e) => {
      if (!this.live || !this.launched) return;
      if (e.ctrlKey && e.key.toLowerCase() === "k") {
        e.preventDefault();
        this.ask();
      }
      if (e.key === "Escape") this.close();
    });
    island.el.addEventListener("contextmenu", (e) => {
      if (!this.live) return;
      e.preventDefault();
      this.menu(e.clientX, e.clientY);
    });
    this.grab();
    this.after(1.4, () => !this.launched && this.toast(true));
  }

  private q<T extends Element = HTMLElement>(s: string) {
    return this.el.querySelector<T>(s)!;
  }

  private after(seconds: number, then: () => void) {
    this.jobs.push({ left: seconds, then });
  }

  // what there is on it

  private build() {
    const icons: App[] = ["bin", "harp", "terminal", "try", "photo", "pdf", "island"];
    this.q(".icons").innerHTML = icons
      .map((a) => `<button type="button" class="app app-${a}" data-app="${a}">${LOOKS[a][1]}<span>${LOOKS[a][0]}</span></button>`)
      .join("");
    this.q(".bar-apps").innerHTML =
      `<button type="button" class="start" aria-label="Start" aria-expanded="false"><svg viewBox="0 0 22 22" aria-hidden="true"><path d="M1 1h9.400v9.400H1zM11.600 1H21v9.400h-9.400zM1 11.600h9.400V21H1zM11.600 11.600H21V21h-9.400z"/></svg></button>` +
      (["harp", "terminal", "try"] as App[])
        .map((a) => `<button type="button" data-task="${a}" aria-label="${LOOKS[a][0]}">${LOOKS[a][1]}</button>`)
        .join("");
    this.q(".tray").innerHTML =
      `<button type="button" class="tray-island" aria-label="Menu of the island" hidden><img src="/icon.svg" alt=""></button><span>${icon("wifi", 16)}${icon("speaker", 16)}${icon("battery", 18)}</span><span class="clock"></span>`;
    this.q(".start-menu").innerHTML =
      `<p>Pinned</p><div>${(["island", "harp", "terminal", "try"] as App[])
        .map((a) => `<button type="button" data-run="${a}">${LOOKS[a][1]}<span>${LOOKS[a][0].replace(/\..*/, "")}</span></button>`)
        .join("")}</div><p>Leave the screen</p><nav><a href="#pictures">Pictures</a><a href="/download">Download</a><a href="https://github.com/Bluejutzu/island">Source</a></nav>`;
    this.q(".toast").innerHTML =
      `<img src="/icon.svg" alt=""><div><b>Island isn’t running yet</b><span>Open it, and look at the top of the screen.</span></div><button type="button" class="shut" aria-label="Close">${icon("close", 14)}</button><button type="button" class="go">Open Island.exe</button>`;

    this.q(".start").addEventListener("click", (e) => {
      e.stopPropagation();
      this.start(!!this.q(".start-menu").hidden);
    });
    this.q(".toast .go").addEventListener("click", () => this.run("island"));
    this.q(".toast .shut").addEventListener("click", () => this.toast(false));
    this.q(".tray-island").addEventListener("click", (e) => {
      const r = (e.currentTarget as Element).getBoundingClientRect();
      e.stopPropagation();
      this.menu(r.left, r.top - 10);
    });
    this.el.addEventListener("click", (e) => {
      const t = e.target as Element;
      const run = t.closest<HTMLElement>("[data-run]")?.dataset.run as App | undefined;
      const task = t.closest<HTMLElement>("[data-task]")?.dataset.task as App | undefined;
      if (run) this.run(run);
      if (task) {
        const w = this.windows.get(task);
        if (w?.classList.contains("on") && +w.style.zIndex === this.front) this.shut(task);
        else this.run(task);
      }
      if (!t.closest(".start-menu") || run) this.start(false);
    });
  }

  private start(on: boolean) {
    this.q(".start-menu").hidden = !on;
    this.q(".start").setAttribute("aria-expanded", String(on));
  }

  private toast(on: boolean) {
    this.q(".toast").classList.toggle("on", on);
    this.q(".toast").inert = !on;
  }

  /** Icons can be moved around, and files dropped on the island. */
  private grab() {
    this.q(".icons").addEventListener("pointerdown", (e) => {
      const app = (e.target as Element).closest<HTMLElement>("[data-app]");
      if (!app || e.button) return;
      const name = app.dataset.app as App;
      const file = name === "photo" || name === "pdf";
      const from = { x: e.clientX, y: e.clientY };
      const [ox, oy] = [+(app.dataset.x ?? 0), +(app.dataset.y ?? 0)];
      let far = false;
      app.setPointerCapture(e.pointerId);
      const go = (e: PointerEvent) => {
        const [dx, dy] = [e.clientX - from.x, e.clientY - from.y];
        if (!far && Math.hypot(dx, dy) < 6) return;
        far = true;
        app.classList.add("held");
        app.style.translate = `${ox + dx}px ${oy + dy}px`;
        this.dropping = file && this.launched && this.thrown === null && this.distance(e.clientX, e.clientY) < 150;
      };
      const end = (e: PointerEvent) => {
        app.removeEventListener("pointermove", go);
        app.classList.remove("held");
        if (!far) return;
        const drops = this.dropping && this.distance(e.clientX, e.clientY) < 40;
        if (drops) this.shelve(name);
        // a file stays where it is, the island only remembers it
        const [x, y] = this.dropping ? [ox, oy] : [ox + e.clientX - from.x, oy + e.clientY - from.y];
        this.dropping = false;
        app.dataset.x = String(x);
        app.dataset.y = String(y);
        app.style.translate = `${x}px ${y}px`;
        this.dragged = performance.now();
      };
      app.addEventListener("pointermove", go);
      app.addEventListener("pointerup", end, { once: true });
      app.addEventListener("pointercancel", end, { once: true });
    });
    this.q(".icons").addEventListener("click", (e) => {
      const app = (e.target as Element).closest<HTMLElement>("[data-app]");
      // letting go after dragging is a click too
      if (app && performance.now() - this.dragged > 80) this.run(app.dataset.app as App);
    });
  }

  private shelve(name: App) {
    const file = { name: LOOKS[name][0], picture: name === "photo" ? SUNSET : undefined };
    this.files = [...this.files.filter((f) => f.name !== file.name), file];
    this.open = "shelf";
    this.left = this.pointer.mouse ? 0 : -2;
    this.tick("drop");
  }

  // windows

  private run(app: App) {
    this.start(false);
    if (app === "island") return this.launch();
    if (app === "photo") this.window(app, 520, 360, `<div class="view" style='background:${SUNSET}'></div>`);
    if (app === "pdf")
      this.window(
        app,
        380,
        330,
        `<div class="paper"><b>Invoice</b><p><span>1 × Island for Windows</span><span>0.00</span></p><p><span>Account, ads, tracking</span><span>none</span></p><p class="sum"><span>To pay</span><span>0.00</span></p></div>`,
      );
    if (app === "bin")
      this.window(
        app,
        420,
        300,
        `<ul class="files">${BIN.map((f) => `<li>${LOOKS.try[1]}<span>${f}</span></li>`).join("")}</ul>`,
      );
    if (app === "harp") this.harp();
    if (app === "terminal") this.terminal();
    if (app === "try") this.todo();
  }

  private window(app: App, w: number, h: number, html: string, place?: [number, number]) {
    let el = this.windows.get(app);
    if (!el) {
      el = document.createElement("section");
      el.className = `win win-${app}`;
      el.setAttribute("aria-label", LOOKS[app][0]);
      el.innerHTML = `<header>${LOOKS[app][1]}<span>${LOOKS[app][0]}</span><button type="button" aria-label="Close">${icon("close", 16)}</button></header><div class="in"></div>`;
      this.q(".windows").append(el);
      this.windows.set(app, el);
      el.querySelector(".in")!.innerHTML = html;
      const [vw, vh] = [innerWidth, innerHeight];
      const wide = Math.min(w, vw - 24);
      const high = Math.min(h, vh - 260);
      const n = this.windows.size;
      const [x, y] = place ?? [vw * 0.42 + n * 26, vh * 0.3 + n * 22];
      el.style.width = `${wide}px`;
      el.style.height = `${high}px`;
      el.style.left = `${clamp(x, 12, vw - wide - 12)}px`;
      el.style.top = `${clamp(y, 200, vh - high - 64)}px`;
      el.addEventListener("pointerdown", () => this.raise(app));
      el.querySelector("header button")!.addEventListener("click", () => this.shut(app));
      const head = el.querySelector("header")!;
      head.addEventListener("pointerdown", (e) => {
        if ((e.target as Element).closest("button")) return;
        const [ox, oy] = [e.clientX - el!.offsetLeft, e.clientY - el!.offsetTop];
        head.setPointerCapture(e.pointerId);
        const go = (e: PointerEvent) => {
          el!.style.left = `${clamp(e.clientX - ox, 80 - wide, innerWidth - 80)}px`;
          el!.style.top = `${clamp(e.clientY - oy, 0, innerHeight - 90)}px`;
        };
        head.addEventListener("pointermove", go);
        head.addEventListener("pointerup", () => head.removeEventListener("pointermove", go), { once: true });
      });
    }
    el.classList.add("on");
    el.inert = false;
    this.el.querySelector(`[data-task=${app}]`)?.classList.add("on");
    this.raise(app);
    return el;
  }

  private raise(app: App) {
    const el = this.windows.get(app)!;
    if (+el.style.zIndex !== this.front || this.front === 10) el.style.zIndex = String(++this.front);
  }

  private shut(app: App) {
    const el = this.windows.get(app)!;
    el.classList.remove("on");
    el.inert = true;
    this.el.querySelector(`[data-task=${app}]`)?.classList.remove("on");
  }

  private harp() {
    const fresh = !this.windows.has("harp");
    const el = this.window(
      "harp",
      360,
      264,
      `<ul class="songs">${SONGS.map((s, i) => `<li><button type="button" data-song="${i}" style="--lit:${css(s.accent)}"><b style='background-image:${s.cover}'></b><span>${s.title}<small>${s.artist}</small></span><em>${clock(s.length)}</em></button></li>`).join("")}</ul>`,
      innerWidth < 720 ? [12, 200] : [innerWidth * 0.62, innerHeight * 0.3],
    );
    if (!fresh) return;
    el.addEventListener("click", (e) => {
      const b = (e.target as Element).closest<HTMLElement>("[data-song]");
      if (!b) return;
      const song = SONGS[+b.dataset.song!];
      if (song === this.song) this.toggle();
      else this.play(song);
    });
  }

  private todo() {
    const fresh = !this.windows.has("try");
    const el = this.window(
      "try",
      400,
      346,
      `<ul class="todo">${TODO.map(([k, t]) => `<li><button type="button" data-todo="${k}"><i>${icon("tick", 12)}</i>${t}</button></li>`).join("")}</ul><p>Then scroll down to step away from the screen.</p>`,
      innerWidth < 720 ? [12, innerHeight] : [innerWidth * 0.62 - 440, innerHeight * 0.3 + 40],
    );
    if (!fresh) return;
    el.addEventListener("click", (e) => {
      const key = (e.target as Element).closest<HTMLElement>("[data-todo]")?.dataset.todo;
      const what = TODO.find(([k]) => k === key)?.[2];
      if (what === "quick") this.ask();
      else if (what) this.run(what);
      else if (key && this.launched) this.say({ icon: "up", text: key === "drop" ? "Drop it right here" : "Up here" }, 2.4);
    });
  }

  private tick(key: string) {
    this.done.add(key);
    this.windows.get("try")?.querySelector(`[data-todo=${key}]`)?.classList.add("done");
  }
  private done = new Set<string>();

  private terminal() {
    const fresh = !this.windows.has("terminal");
    const el = this.window(
      "terminal",
      560,
      320,
      `<div class="log" role="log"></div><label><span>PS C:\\Users\\you&gt;</span><input aria-label="A command" spellcheck="false" autocomplete="off" autocapitalize="off"></label><div class="tips">${['island timer tea 5', 'island ask "Deploy?" Yes No', 'island run npm test', "claude"].map((c) => `<button type="button">${c}</button>`).join("")}</div>`,
      innerWidth < 720 ? [12, innerHeight] : [innerWidth * 0.3, innerHeight * 0.42],
    );
    const field = el.querySelector("input")!;
    if (this.pointer.mouse) field.focus({ preventScroll: true });
    if (!fresh) return;
    this.print("Type a command, or click one below.");
    field.addEventListener("keydown", (e) => {
      if (e.key !== "Enter") return;
      this.command(field.value);
      field.value = "";
    });
    el.querySelector(".tips")!.addEventListener("click", (e) => {
      const b = (e.target as Element).closest("button");
      if (b) this.command(b.textContent!);
    });
  }

  private print(text: string, kind = "") {
    const log = this.windows.get("terminal")?.querySelector(".log");
    if (!log) return;
    const p = document.createElement("p");
    p.className = kind;
    p.textContent = text;
    log.append(p);
    log.scrollTop = log.scrollHeight;
  }

  private command(typed: string) {
    const line = typed.trim();
    this.print(`PS C:\\Users\\you> ${line}`, "typed");
    if (!line) return;
    const words = [...line.matchAll(/"([^"]*)"|(\S+)/g)].map((m) => m[1] ?? m[2]);
    const [name, what, ...rest] = words;
    if (name === "clear" || name === "cls") {
      this.windows.get("terminal")!.querySelector(".log")!.innerHTML = "";
      return;
    }
    if (!["island", "claude", "help"].includes(name))
      return this.print(`${name}: this terminal only knows island, claude and clear.`, "bad");
    if (name !== "help" && !this.launched)
      return this.print("The island isn’t running. Open Island.exe on the desktop.", "bad");
    if (name === "claude") return this.claude();
    if (what === "timer") {
      const t = timerOf(rest.join(" "));
      if (!t) return this.print("Like this: island timer tea 5", "bad");
      this.time(t);
      return this.print(`${t.label} is running, for ${span(t.total)}.`);
    }
    if (what === "ask") {
      const [title = "Sure?", ...answers] = rest;
      const list = answers.length ? answers.slice(0, 3) : ["Yes", "No"];
      this.print("Waits for a click on the island...", "quiet");
      this.asked = {
        title,
        detail: "Asked by the terminal.",
        answers: list,
        then: (i) => this.print(list[i]),
      };
      return;
    }
    if (what === "push") {
      const text = rest[0] ?? "Backup";
      const far = rest.indexOf("--progress");
      if (rest.includes("--done")) this.say({ icon: "tick", text: `${text} is done`, colour: "#6bd98c" });
      else this.say({ icon: "", text, ring: clamp((+rest[far + 1] || 40) / 100), end: `${+rest[far + 1] || 40}%`, colour: "#ffc49a" }, 5);
      return;
    }
    if (what === "run") {
      const text = rest.join(" ") || "npm test";
      this.print("Running...", "quiet");
      this.say({ icon: "", text, ring: 0.3, end: "0:00", colour: "#ffc49a" }, 3);
      this.after(3, () => {
        this.say({ icon: "tick", text: `${rest[0] ?? "npm"} is done`, end: "0:03", colour: "#6bd98c" });
        this.print("Done in 3 seconds.");
      });
      return;
    }
    if (what === "shelf") return this.shelve("photo");
    if (what === "settings") return this.menu(innerWidth / 2 - 100, 90);
    for (const l of [
      'island timer tea 5                starts a timer',
      'island ask "Deploy?" Yes No       waits for a click',
      'island push "Backup" --progress 40',
      "island run npm test               tells you how it ended",
      "island shelf beach.webp           puts a file on the shelf",
      "claude                            asks before it does things",
    ])
      this.print(l, "quiet");
  }

  private claude() {
    this.print("● I’ll run the tests first.", "claude");
    this.chat = { name: "shop", does: "Runs npm test", state: "waiting", since: 0 };
    this.after(0.8, () => {
      this.asked = {
        title: "Claude wants to run, in shop",
        detail: "npm test -- --coverage && npm run build",
        answers: ["Allow", "Deny", "In the terminal"],
        claude: true,
        then: (i) => {
          this.tick("claude");
          if (i) {
            this.print(i === 1 ? "● Alright, I won’t." : "● Allowed here in the terminal.", "claude");
            this.chat = null;
            return;
          }
          this.print("● npm test", "claude");
          this.chat = { ...this.chat!, state: "busy" };
          this.picked = this.song ? "song" : "chat";
          this.after(5, () => {
            if (!this.chat) return;
            this.chat = { ...this.chat, state: "done", does: "Done" };
            this.print("● 42 tests passed. It’s your turn.", "claude");
            this.say({ icon: "claude", text: "shop is done", colour: "#d97757" });
            this.after(8, () => (this.chat = null));
          });
        },
      };
    });
  }

  // the island

  private launch() {
    this.toast(false);
    if (this.launched) {
      this.thrown = null;
      return this.say({ icon: "up", text: "It’s up here" }, 2);
    }
    this.launched = true;
    this.q(".tray-island").hidden = false;
    this.el.classList.add("launched");
    this.after(0.55, () => (this.hello = this.live));
  }

  private say(note: Note, seconds = 3.5) {
    this.notes = [{ note, left: seconds }];
  }

  private play(song: Song) {
    this.song = song;
    this.at = 0;
    this.picked = "song";
    this.playing = true;
    this.sound.play(song);
    if (this.launched) this.tick("play");
  }

  private toggle() {
    if (!this.song) return;
    this.playing = !this.playing;
    this.pausedFor = 0;
    if (this.playing) this.sound.play(this.song);
    else this.sound.pause();
  }

  private skip(by: number) {
    if (!this.song) return;
    if (by < 0 && this.at > 4) return void (this.at = 0);
    const now = SONGS.indexOf(this.song);
    const to = this.shuffle ? now + 1 + Math.floor(Math.random() * 2) : now + by;
    this.play(SONGS[(to + SONGS.length) % SONGS.length]);
  }

  private time(t: NonNullable<Want["timer"]>) {
    this.timer = { ...t };
    this.rang = false;
    if (!this.song) this.picked = "timer";
    this.tick("timer");
  }

  private ask() {
    this.thrown = null;
    this.hello = false;
    this.quick = { typed: "", ...answer("") };
  }

  private close() {
    this.open = this.quick = null;
    this.big = this.tabs = this.hello = false;
  }

  private act(act: string, value?: number | string) {
    if (!this.live) return;
    const [name, more] = act.split(/:(.*)/);
    if (name === "tab") this.open = more as Tab;
    if (name === "open" && !this.open && !this.asked && !this.quick && !this.hello && !this.rang) {
      const main = this.acts()[0];
      this.open = !main ? "home" : main === "song" ? "music" : main === "timer" ? "clock" : "going";
      this.notes = [];
      this.left = 0;
      this.tick("open");
    }
    if (name === "swap") this.picked = this.acts()[1] ?? this.picked;
    if (name === "start") {
      this.hello = false;
      // there's only room for one on a phone, and the list opens the other
      if (innerWidth >= 720) this.run("harp");
      this.run("try");
      this.after(0.7, () => !this.open && !this.song && this.say({ icon: "up", text: this.pointer.mouse ? "Come closer :)" : "Tap me :)" }, 3));
    }
    if (name === "toggle") this.toggle();
    if (name === "next") this.skip(1);
    if (name === "previous") this.skip(-1);
    if (name === "shuffle") this.shuffle = !this.shuffle;
    if (name === "repeat") this.repeat = !this.repeat;
    if (name === "large") this.big = true;
    if (name === "small") this.big = false;
    if (name === "harp") this.run("harp");
    if (name === "mute") this.muted = !this.muted;
    if (name === "volume") [this.volume, this.muted] = [value as number, false];
    if (name === "light") this.light = value as number;
    if (name === "seek" && this.song) this.at = (value as number) * this.song.length;
    if (name === "mic") this.mic = !this.mic;
    if (name === "awake") this.awake = !this.awake;
    if (name === "timer") this.time({ label: "Timer", left: +more * 60, total: +more * 60 });
    if (name === "typed") {
      const t = timerOf(value as string);
      if (t) this.time(t);
    }
    if (name === "focus") this.time({ label: "Focus", left: 1500, total: 1500 });
    if (name === "minute") {
      const was = this.rang || !this.timer ? { label: this.timer?.label ?? "Timer", left: 0, total: 0 } : this.timer;
      this.timer = { ...was, left: was.left + 60, total: was.total + 60 };
      this.rang = false;
    }
    if (name === "stop") {
      this.timer = null;
      this.rang = false;
    }
    if (name === "forget") this.chat = null;
    if (name === "clear") this.files = [];
    if (name === "remove") this.files = this.files.filter((f) => f.name !== more);
    if (name === "reply" && this.asked) {
      const { then } = this.asked;
      this.asked = null;
      then(+more);
    }
    if (name === "asked") this.quick = { typed: value as string, ...answer(value as string) };
    if (name === "answer") this.answered(value as string);
    if (name === "close") this.close();
  }

  private answered(typed: string) {
    const a = answer(typed);
    if (!a.answer) return;
    this.tick("quick");
    this.quick = null;
    if (a.icon === "clock") return this.time(timerOf(typed)!);
    if (a.icon === "music") return /^next/i.test(typed) ? this.skip(1) : this.song ? this.toggle() : this.play(SONGS[0]);
    if (a.icon === "note") return this.say({ icon: "note", text: "Noted" });
    navigator.clipboard?.writeText(a.answer).catch(() => {});
    this.say({ icon: "tick", text: `${a.answer} copied` });
  }

  /** On a right click: how it looks, and getting rid of it. */
  private menu(x: number, y: number) {
    document.querySelector(".menu")?.remove();
    const el = document.createElement("div");
    el.className = "menu";
    const tints = ["#ffc49a", "#ff9eb8", "#c7b3ff", "#8fccff", "#8fe6b8", "#ffde78"];
    el.innerHTML = `<button type="button" data-m="look">${this.floating ? "Grow from the edge" : "Let it float"}</button><div>${tints.map((c) => `<button type="button" data-m="${c}" aria-label="Colour ${c}" style="background:${c}"></button>`).join("")}</div><button type="button" data-m="hide">${this.thrown === null ? "Hide it" : "Bring it back"}</button><button type="button" class="risky" data-m="quit">Quit</button>`;
    document.body.append(el);
    el.style.left = `${clamp(x, 8, innerWidth - el.offsetWidth - 8)}px`;
    el.style.top = `${clamp(y > innerHeight / 2 ? y - el.offsetHeight : y, 8, innerHeight - el.offsetHeight - 8)}px`;
    const off = (e: Event) => {
      if (e.target instanceof Node && el.contains(e.target)) {
        const m = (e.target as Element).closest<HTMLElement>("[data-m]")?.dataset.m;
        if (!m) return;
        if (m === "look") this.floating = !this.floating;
        else if (m === "hide") this.throw(this.thrown === null ? 0.3 : null);
        else if (m === "quit") this.quit();
        else this.island.el.style.setProperty("--tint", m);
        if (m.startsWith("#")) return;
      }
      el.remove();
      removeEventListener("click", off, true);
    };
    setTimeout(() => addEventListener("click", off, true), 0);
  }

  private quit() {
    this.close();
    this.launched = false;
    this.thrown = null;
    this.asked = this.chat = this.timer = null;
    this.rang = false;
    this.notes = [];
    this.q(".tray-island").hidden = true;
    this.el.classList.remove("launched");
    this.after(1, () => !this.launched && this.toast(true));
  }

  private throw(force: number | null) {
    this.thrown = force;
    this.push = undefined;
    this.handle = false;
    if (force !== null) {
      this.close();
      this.rests = 0;
      this.tick("throw");
    }
  }

  // the pointer

  /** How far a point is from the island, in its own units. */
  private distance(x: number, y: number) {
    const p = this.island.pose;
    const [ux, uy] = [(x - innerWidth / 2) / this.scale, y / this.scale];
    const dx = Math.max(0, Math.abs(ux) - p.width / 2);
    return Math.hypot(dx, Math.max(0, uy - p.gap - p.height));
  }

  private moved(e: PointerEvent) {
    this.pointer = { x: e.clientX, y: e.clientY, mouse: e.pointerType === "mouse" };
  }

  private pressed(e: PointerEvent) {
    this.moved(e);
    if (!this.live || !this.launched) return;
    const t = e.target as Element;
    if (!t.closest(".isl, .menu")) this.close();
    // a finger can't rest at the edge, so a tap there does
    if (!this.pointer.mouse && this.thrown !== null && e.clientY < 40) this.thrown = null;
    if (!t.closest(".handle")) return;
    e.preventDefault();
    const from = e.clientY / this.scale;
    const high = this.island.pose.height;
    const tips = clamp(high * 0.3, 14, 54);
    let [at, speed, last] = [from, 0, performance.now()];
    this.push = 0;
    const go = (e: PointerEvent) => {
      const [now, y] = [performance.now(), e.clientY / this.scale];
      const dt = Math.max(0.001, (now - last) / 1000);
      speed += ((y - at) / dt - speed) * (1 - Math.exp(-dt / 0.03));
      [at, last] = [y, now];
      this.push = (from - at) / tips;
      if (from - at >= 9 && (at <= 3 || this.push >= 1)) end();
    };
    const end = () => {
      removeEventListener("pointermove", go);
      removeEventListener("pointerup", end);
      removeEventListener("pointercancel", end);
      if (this.push === undefined) return;
      const throws = from - at >= 9 && (at <= 3 || this.push >= 1 || speed <= -450);
      if (throws) this.throw(clamp((-speed - 200) / 1800));
      else this.push = undefined;
    };
    addEventListener("pointermove", go);
    addEventListener("pointerup", end);
    addEventListener("pointercancel", end);
  }

  private look(dt: number) {
    const { x, y, mouse } = this.pointer;
    const far = this.distance(x, y);
    const p = this.island.pose;
    const here = mouse && this.live && y >= 0;
    this.near = here ? clamp(1 - far / 140) : 0;
    this.over = here && far === 0 && p.height > 2;
    const down = y / this.scale - p.gap;
    const page = p.height - (this.tabs ? 38 : 16);
    this.tabs = !!this.open && !this.big && (!mouse || (this.over && down > page - (this.tabs ? 14 : 8)));

    const onHandle = this.handle && Math.abs(x - innerWidth / 2) < 40 * this.scale && far < 26;
    const lower = this.over && down >= p.height - 9;
    this.lower = lower || onHandle ? this.lower + dt : 0;
    this.handle = this.launched && this.thrown === null && (this.push !== undefined || this.lower > 0.35 || (!mouse && !!this.open));

    if (this.thrown !== null) {
      const there = here && y <= 8 && Math.abs(x - innerWidth / 2) < 130;
      this.rests = there ? this.rests + dt : 0;
      if (this.rests > 0.5) this.throw(null);
    }
    const busy = this.push !== undefined || this.dropping || this.island.el.contains(document.activeElement?.closest("input") ?? null);
    if (this.open && mouse && !this.over && !onHandle && !busy) {
      this.left += dt;
      if (this.left > (far > 120 ? 0.22 : 0.42)) this.close();
    } else if (this.left > 0) this.left = 0;
    else if (this.left < 0) this.left = Math.min(0, this.left + dt);
  }

  private acts(): Act[] {
    const all: Act[] = [];
    if (this.song && (this.playing || this.pausedFor < 8)) all.push("song");
    if (this.timer && !this.rang) all.push("timer");
    if (this.chat) all.push("chat");
    const i = Math.max(0, all.indexOf(this.picked));
    return [...all.slice(i), ...all.slice(0, i)];
  }

  want(dt: number, scale: number, away: number): Want {
    this.scale = scale;
    for (const j of [...this.jobs])
      if ((j.left -= dt) <= 0) {
        this.jobs.splice(this.jobs.indexOf(j), 1);
        j.then();
      }
    this.sound.set(this.muted ? 0 : this.volume, away);
    if (this.playing && this.song) {
      this.at += dt;
      if (this.at >= this.song.length) this.repeat ? (this.at = 0) : this.skip(1);
    } else this.pausedFor += dt;
    if (this.timer && !this.rang && (this.timer.left -= dt) <= 0) {
      this.rang = true;
      this.thrown = null;
      this.after(12, () => this.rang && this.act("stop"));
    }
    if (this.chat) this.chat.since += dt;
    if (this.notes.length && (this.notes[0].left -= dt) <= 0) this.notes = [];
    if (this.asked) this.thrown = null;
    this.look(dt);
    this.shows();

    const [main, second] = this.acts();
    const chatNote: Note | null = this.chat && {
      icon: "claude",
      text: this.chat.name,
      ring: this.chat.state === "busy" ? 0.36 : 1,
      end: clock(this.chat.since),
      colour: this.chat.state === "waiting" ? AMBER : this.chat.state === "done" ? "#6bd98c" : "#ffc49a",
    };
    const view: Want["view"] = !this.launched
      ? "away"
      : this.dropping
        ? "shelf"
        : this.quick
          ? "quick"
          : this.rang
            ? "rang"
            : this.asked
              ? "asks"
              : this.hello
                ? "hello"
                : this.open
                  ? this.big && this.open === "music" && this.song
                    ? "large"
                    : TABS[TABS.indexOf(this.open)]
                  : this.notes.length
                    ? "note"
                    : main === "chat"
                      ? "note"
                      : (main ?? "rest");
    return {
      view,
      near: this.near,
      over: this.over,
      tabs: this.tabs,
      floating: this.floating,
      song: this.song && (this.playing || this.open || this.pausedFor < 8) ? this.song : null,
      playing: this.playing,
      at: this.at,
      shuffle: this.shuffle,
      repeat: this.repeat,
      volume: this.volume,
      muted: this.muted,
      light: this.light,
      mic: this.mic,
      awake: this.awake,
      timer: this.timer,
      chat: this.chat,
      side: second ?? null,
      note: this.notes[0]?.note ?? chatNote,
      ask: this.asked,
      files: this.files,
      quick: this.quick,
      handle: this.handle,
      push: this.push,
      thrown: this.thrown,
    };
  }

  /** What the windows and the taskbar say about all that. */
  private shows() {
    const now = new Date();
    const words = `${now.toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" })}\n${now.toLocaleDateString("en-GB")}`;
    const el = this.q(".clock");
    if (el.textContent !== words) el.textContent = words;
    this.el.style.setProperty("--dim", String((1 - this.light) * 0.6));
    this.windows.get("harp")?.querySelectorAll<HTMLElement>("[data-song]").forEach((b, i) => {
      b.classList.toggle("on", SONGS[i] === this.song);
      b.classList.toggle("plays", SONGS[i] === this.song && this.playing);
    });
    for (const k of this.done) this.windows.get("try")?.querySelector(`[data-todo=${k}]:not(.done)`)?.classList.add("done");
  }

  /** Someone scrolled away: nothing stays open behind them. */
  leave() {
    this.live = false;
    this.close();
    this.start(false);
    this.toast(false);
    document.querySelector(".menu")?.remove();
    (document.activeElement as HTMLElement | null)?.blur?.();
    if (calm()) this.sound.pause();
  }

  back() {
    this.live = true;
    if (!this.launched) this.after(1, () => !this.launched && this.toast(true));
  }
}
