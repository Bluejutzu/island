// What goes with the island: a page for each app you can connect, the ones whose music shows up by
// itself, one with all of them, and the page you see after downloading. Names, marks and what each
// plays come from the list the island itself has, in ../../src/pc/apps.rs.

import { GUIDES, type Guide } from "./guides.ts";
import { OURS } from "../legal/credits.ts";
import { read, safe, size } from "../legal/text.ts";
import { icon } from "../src/icons.ts";
import { html } from "../src/releases.ts";
import { BARS } from "../src/tracks.ts";

interface Step {
  title: string;
  text: string;
  /** Where that is in the picture, in its pixels. Without one it shows all of it. */
  at?: [x: number, y: number];
  /** It's a button, so it gets a ring. */
  ring?: boolean;
  /** What the island does then, instead of a picture. See ../src/previews.ts. */
  shows?: string;
  /** Only if the island may like songs there, or only if not. */
  likes?: boolean;
}
interface App {
  name: string;
  mark: string;
  /** What flows behind its name. */
  colours: string[];
  about: string;
  connect: string;
  /** What the island looks like with it. */
  shows: string;
  picture?: [name: string, alt: string];
  steps: Step[];
  /** How to get rid of it again. */
  off: string;
}

const APPS: Record<string, App> = {
  spotify: {
    name: "Spotify",
    mark: "spotify",
    colours: ["#1ed760", "#0fae6c", "#0b6b58", "#0a2f2a"],
    about: "Like songs, fill playlists, and see what comes next.",
    connect: "Its songs show up by themselves. For likes, playlists and the next song, click *Connect* under *Settings › Spotify*.",
    shows: "song",
    picture: ["likes", "The big player, with a heart and a plus beside the song"],
    steps: [
      { title: "Like a song", text: "Open the player and click the heart. Click it again to take that back.", at: [610, 506], ring: true, likes: true },
      { title: "Add it to a playlist", text: "The plus in the big player lists your playlists. Type a few letters to find one.", at: [607, 551], ring: true, likes: true },
      { title: "See what comes next", text: "It comes out on an island of its own. Click it to go there, and choose when it shows under *Settings › Spotify*.", shows: "next" },
      { title: "Use your keyboard", text: "Like the song that plays without opening anything. You pick the keys under *Settings › Shortcuts*.", shows: "keys", likes: true },
      { title: "Like songs too", text: "Turn on *Like button* under *Settings › Spotify*, then click *Connect* there again.", at: [610, 506], ring: true, likes: false },
    ],
    off: "*Settings › Spotify › Disconnect* deletes the key from your PC.",
  },
  "google-calendar": {
    name: "Google Calendar",
    mark: "googlecalendar",
    colours: ["#4285f4", "#34a853", "#2b5fd9", "#fbbc04"],
    about: "Your week, the next meeting, and new events in a sentence.",
    connect: "Click *Connect* under *Settings › Calendar*. Google only lets a few people in so far, and asks them to sign in again every week.",
    shows: "meeting",
    picture: ["calendar", "A week with meetings and a trip, and the day you picked beside it"],
    steps: [
      { title: "Add an event", text: "Click the plus and type it the way you’d say it, such as `lunch with Sam tomorrow at 1`. It’s in your Google Calendar too.", at: [1569, 43], ring: true },
      { title: "Change or delete one", text: "Click an event to open it. The pen changes it and the bin deletes it, here and at Google.", at: [1417, 488] },
      { title: "Join a meeting", text: "A button beside it opens the call, in Teams, Zoom, Meet and others.", at: [1607, 326], ring: true },
      { title: "See more of it", text: "Switch between a day, a week, a month and a map on the big island.", at: [405, 45] },
    ],
    off: "*Settings › Calendar › Disconnect* deletes the key, on your PC and at Google.",
  },
  microsoft: {
    name: "Outlook and To Do",
    mark: "microsoft",
    colours: ["#0f8ce0", "#2564cf", "#17408f", "#101f4d"],
    about: "Your calendar and tasks at Microsoft.",
    connect: "Open *Settings › Apps*, pick *Outlook* and click *Connect* and sign in in your browser. It’s for personal accounts, not those from work or school.",
    shows: "meeting",
    picture: ["calendar", "A week with meetings and a trip, and the day you picked beside it"],
    steps: [
      { title: "See what’s on", text: "Events from all your Outlook calendars are on the island, with the next one counting down.", at: [405, 45] },
      { title: "Join a meeting", text: "A button beside it opens the call, in Teams, Zoom, Meet and others.", at: [1607, 326], ring: true },
      { title: "Open it in Outlook", text: "Click an event, then the pen, to change it in your browser.", at: [1417, 488] },
      { title: "Tick off your tasks", text: "They’re with your notes on the shelf, and a tick there is one in To Do. Those with a day are in the calendar as well.", at: [1000, 150] },
    ],
    off: "*Disconnect* is in the same place, and deletes the key from your PC.",
  },
  github: {
    name: "GitHub",
    mark: "github",
    colours: ["#8957e5", "#1f6feb", "#3a4150", "#238636"],
    about: "Reviews, checks and pushes of the repositories you choose.",
    connect: "Click *Connect* under *Settings › GitHub*. The code is copied already, so paste it on GitHub’s page and say yes.",
    shows: "checks",
    picture: ["changes", "The files of a commit on the left, and what changed in one of them on the right"],
    steps: [
      { title: "Choose your repositories", text: "Pick one it suggests, type `owner/name` or paste a link, under *Settings › GitHub*. You hear about what happens in them, and a click on a note opens it on GitHub.", shows: "github" },
      { title: "Read what changed", text: "Click a commit or a pull request. Its files are on the left, and the code is beside them.", at: [286, 496] },
      { title: "Find out why a check failed", text: "*Checks* lists how each of them went.", at: [1410, 53] },
      { title: "Go on in your browser", text: "The globe opens what you’re looking at on GitHub.", at: [1543, 53], ring: true },
    ],
    off: "*Settings › GitHub › Disconnect* deletes the key from your PC.",
  },
  gitlab: {
    name: "GitLab",
    mark: "gitlab",
    colours: ["#fc6d26", "#e24329", "#7b3fa0", "#2e1f4d"],
    about: "Reviews, mentions and failed checks from your to-do list.",
    connect: "Open *Settings › Apps*, pick *GitLab* and click *Connect*. It opens the page where you make a token that may only read. Copy it, then click *Connect* again.",
    shows: "gitlab",
    steps: [
      { title: "Hear what’s new", text: "A note tells you when someone wants your review, mentions you, or a check failed.", shows: "gitlab" },
      { title: "Go there with a click", text: "Click the note, and the merge request opens in your browser.", shows: "review" },
      { title: "Use your own GitLab", text: "Copy its address, a space and the token, such as `git.example.com glpat-…`, then connect.", shows: "gitlab" },
    ],
    off: "*Disconnect* is in the same place, and deletes the token from your PC. Remove it at GitLab too if you don’t need it any more.",
  },
  obs: {
    name: "OBS",
    mark: "obsstudio",
    colours: ["#8b87a3", "#57536e", "#35324a", "#1b1a26"],
    about: "How long you’ve been recording or live.",
    connect: "Switch on the WebSocket server in OBS, under *Tools*. Then open *Settings › Apps*, pick *OBS* and click *Connect*. There’s no password to copy.",
    shows: "records",
    steps: [
      { title: "See that it’s running", text: "Start recording or go live, and the island counts along. It also says when you paused.", shows: "records" },
      { title: "Find the file", text: "A note comes when a recording or a replay is saved. Click it to see the file in its folder.", shows: "saved" },
      { title: "Go back to OBS", text: "Click what’s running on the island, and OBS comes to the front.", shows: "live" },
    ],
    off: "*Disconnect* is in the same place. Nothing changes in OBS.",
  },
  twitch: {
    name: "Twitch",
    mark: "twitch",
    colours: ["#a970ff", "#9146ff", "#5a2ca0", "#25124a"],
    about: "Who’s live of those you follow.",
    connect: "Open *Settings › Apps*, pick *Twitch* and click *Connect*, and say yes on Twitch’s page. The code is filled in already.",
    shows: "golive",
    steps: [
      { title: "Don’t miss the start", text: "A note comes when someone you follow goes live. Click it to open the stream.", shows: "golive" },
      { title: "See who’s on", text: "Up to eight of them are on a card on the page *Yours*, with what they play.", shows: "streams" },
    ],
    off: "*Disconnect* is in the same place, and deletes the key from your PC.",
  },
  ntfy: {
    name: "ntfy",
    mark: "ntfy",
    colours: ["#56bda8", "#317f6f", "#1f5a66", "#123038"],
    about: "Messages from your own scripts and servers.",
    connect: "Copy the address of a topic, such as `ntfy.sh/my-topic`. Then open *Settings › Apps*, pick *ntfy* and click *Connect*.",
    shows: "ntfy",
    steps: [
      { title: "Send yourself something", text: "Type `curl -d \"Backup is done\" ntfy.sh/my-topic` anywhere, and it’s on your island.", shows: "ntfy" },
      { title: "Keep it quiet", text: "Messages with a low priority stay off the island. Those with a link open it with a click.", shows: "ntfy" },
      { title: "Use your own server", text: "Copy the address of a topic there. Put a comma between several, such as `ntfy.sh/door,backup`.", shows: "ntfy" },
    ],
    off: "*Disconnect* is in the same place, and deletes the address from your PC.",
  },
  "home-assistant": {
    name: "Home Assistant",
    mark: "homeassistant",
    colours: ["#18bcf2", "#1380c4", "#1d4f91", "#14284f"],
    about: "What goes on at home, on a card and in short notes.",
    connect: "Open *Settings › Apps*, pick *Home Assistant* and click *Connect*. You sign in in your browser. If yours isn’t at `homeassistant.local`, copy its address first.",
    shows: "home",
    steps: [
      { title: "Choose what’s on the card", text: "Give up to eight things the label *Island* in Home Assistant. They’re on the page *Yours*, and always up to date.", shows: "home" },
      { title: "Read its notifications", text: "Whatever your automations put there also comes up on the island.", shows: "washing" },
    ],
    off: "*Disconnect* is in the same place, and deletes the key, on your PC and at home.",
  },
  claude: {
    name: "Claude Code",
    mark: "claude",
    colours: ["#d97757", "#b8553a", "#7a3a52", "#3d2130"],
    about: "Answer its questions, and see whose turn it is.",
    connect: "Open *Settings › Apps*, pick *Claude* and click *Connect*. It works in the terminal and in editors.",
    shows: "asks",
    picture: ["chat", "The steps of a chat on the left, its plan and changed files on the right"],
    steps: [
      { title: "Answer without switching", text: "When it wants to run something, you see the whole command. Allow it, deny it, or go to the terminal.", shows: "asks" },
      { title: "See whose turn it is", text: "It’s working, done or waiting for you. Click the chat for everything it did.", at: [1372, 63] },
      { title: "Follow its plan", text: "The big island has the plan, and each file with how many lines changed.", at: [1334, 364] },
      { title: "Go to its window", text: "The arrow brings it to the front.", at: [1488, 63], ring: true },
    ],
    off: "*Disconnect* is in the same place, and takes the hooks out again.",
  },
  codex: {
    name: "Codex",
    mark: "chatgpt",
    colours: ["#6e7bf2", "#4a8fd6", "#34407a", "#1c2340"],
    about: "Answer its questions, and see whose turn it is.",
    connect: "Open *Settings › Apps*, pick *ChatGPT* and click *Connect*. Then type `/hooks` in Codex and allow them once.",
    shows: "done",
    steps: [
      { title: "Answer without switching", text: "When it wants to run something, you see the whole command. Allow it, deny it, or go to the terminal.", shows: "asks" },
      { title: "Know when it’s done", text: "A note tells you. Click it to see the answer, the steps and the files.", shows: "done" },
      { title: "See what it’s doing", text: "While it works, the island shows what it does right now.", shows: "works" },
    ],
    off: "*Disconnect* is in the same place, and takes the hooks out again.",
  },
  copilot: {
    name: "Copilot CLI",
    mark: "copilot",
    colours: ["#8a63d2", "#c0508f", "#3f5fc4", "#241f45"],
    about: "See when it works, waits for you or is done.",
    connect: "Open *Settings › Apps*, pick *Copilot* and click *Connect*. Then start Copilot again.",
    shows: "waits",
    steps: [
      { title: "Know when it asks", text: "It asks in the terminal, and the island tells you that something waits there.", shows: "waits" },
      { title: "Know when it’s done", text: "A note tells you. Click it to see the answer, the steps and the files.", shows: "done" },
    ],
    off: "*Disconnect* is in the same place, and deletes its file with the hooks.",
  },
};

type Kind = "Music" | "Video" | "Browser" | "Tool";
interface Known {
  kind: Kind;
  name: string;
  mark: string;
  about: string;
}
function known(): Known[] {
  const file = read("src/pc/apps.rs");
  const all = [...file.matchAll(/^ {8}app\((\w+), (?:"([^"]+)"|GITHUB), "([^"]*)", "([^"]*)",/gm)].map(
    ([, kind, name, mark, about]) => ({ kind: kind as Kind, name: name ?? "GitHub", mark, about }),
  );
  if (all.length !== +file.match(/DIRECTORY: \[Known; (\d+)\]/)![1]) throw new Error("The list in src/pc/apps.rs looks different than it did");
  return all;
}

/** Of those that have no mark we may use. */
const OWN: Record<string, string> = {
  "Amazon Music": "#1fb6c9",
  Qobuz: "#5b6ee1",
  "Media Player": "#e2574c",
  MusicBee: "#dca02e",
  AIMP: "#e8862e",
  "Films & TV": "#7a5af0",
  Edge: "#1b9de2",
};

const rgb = (c: string) => [1, 3, 5].map((i) => parseInt(c.slice(i, i + 2), 16));
const mix = (a: string, b: string, part: number) => `rgb(${rgb(a).map((v, i) => Math.round(v + (rgb(b)[i] - v) * part)).join(" ")})`;

/** An icon in the island's own style: its mark, on a tile in its colour. */
function tile(name: string, mark: string) {
  const ours = OURS.get(mark);
  const c = ours?.colour ?? OWN[name];
  if (!c) throw new Error(`${name} needs a colour`);
  const [r, g, b] = rgb(c);
  const light = (0.3 * r + 0.59 * g + 0.11 * b) / 255;
  const look = light > 0.95 ? "--a: #3d3d43; --b: #141416; --i: #fff" : `--a: ${mix(c, "#ffffff", 0.14)}; --b: ${mix(c, "#000000", 0.34)}; --i: ${light > 0.72 ? mix(c, "#000000", 0.82) : "#fff"}`;
  return `<span class="icon" style="--c: ${c}; ${look}" aria-hidden="true">${ours?.svg ?? (name === "Media Player" ? icon("music") : `<b>${name[0]}</b>`)}</span>`;
}

const came = (yes: string, no: string) => `<span class="came">${yes}</span><span class="not">${no}</span>`;
const live = () => `<div class="live"><div class="peg"></div><div class="keys" aria-hidden="true"><kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>L</kbd></div></div>`;
const tick = `<svg class="done" viewBox="0 0 24 24" aria-hidden="true"><path d="M5 12.5l4.5 4.5 9.500-10.500" /></svg>`;

/** The colours of a song from edge to edge, and one thing said very large. Long names are as large as fits. */
function top(name: string, colours: string[], below: string, more: string, mark = "", sound = "", who = "", button = "") {
  const longest = Math.max(...name.split(" ").map((w) => w.length));
  let i = mark ? 1 : 0;
  const words = name.split(" ").map((w) => `<span>${[...w].map((l) => `<i style="--i: ${i++}">${l}</i>`).join("")}</span>`);
  return (
    `<section class="top" data-colours="${colours.join(" ")}"><canvas aria-hidden="true"></canvas>${sound && `<div class="beat" aria-hidden="true">${"<i></i>".repeat(BARS)}</div>`}` +
    `<h1 style="--n: ${name.length + (mark || who ? 1.7 : 0)}; --w: ${longest}"><span class="name" role="img" aria-label="${name}">${mark}${words.join(" ")}${who}</span> <span class="now">${below}</span></h1><p>${more}</p>${button}${sound}</section>`
  );
}

const ZOOM = 2.1;
/** Moves the picture so that a place in it is in the middle, or as close as its edges let it. */
function look([wide, high]: number[], at?: [number, number]) {
  if (!at) return "--x: 0%; --y: 0%; --z: 1";
  const [u, v] = [at[0] / wide, at[1] / high];
  const move = (p: number) => `${(Math.min(0, Math.max(1 - ZOOM, 0.5 - p * ZOOM)) * 100).toFixed(2)}%`;
  return `--x: ${move(u)}; --y: ${move(v)}; --z: ${ZOOM}; --u: ${(u * 100).toFixed(2)}%; --v: ${(v * 100).toFixed(2)}%`;
}

/** Step by step, for someone who has never heard of it. */
function guideOf(g: Guide) {
  const list = (tag: string, all: string[]) => `<${tag}>${all.map((l) => `<li>${html(l)}</li>`).join("")}</${tag}>`;
  const part = (p: Guide["parts"][0]["says"][0]) => {
    if (typeof p === "string") return `<p>${html(p)}</p>`;
    if ("code" in p) return `<pre><code>${safe(p.code)}</code></pre>`;
    return "steps" in p ? list("ol", p.steps) : list("ul", p.list);
  };
  const skip = g.parts.find((p) => p.skip);
  return (
    `<section class="guide" id="guide"><h2>${g.title}</h2><p class="about">${html(g.about)}${skip ? ` <a href="#connect">${skip.skip}</a>` : ""}</p>` +
    g.parts.map((p) => `<article${p.skip ? ' id="connect"' : ""}><h3>${p.title}</h3><div>${p.says.map(part).join("")}</div></article>`).join("") +
    `</section>`
  );
}

export function app(page: string) {
  const a = APPS[page];
  if (!a) throw new Error(`There's nothing to say about ${page} yet`);
  // one that does nothing when you click it only confuses
  const idle = a.steps.find((s) => !s.at && !s.shows);
  if (idle) throw new Error(`There's nothing to see for "${idle.title}"`);
  const of = a.picture ? size(`site/public/pictures/${a.picture[0]}.webp`) : [1840, 960];
  const steps = a.steps.map(
    (s) =>
      `<li${s.likes === undefined ? "" : ` data-likes="${s.likes}"`}${s.likes === false ? " hidden" : ""}><button type="button" style="${look(of, s.at)}"${s.ring ? " data-spot" : ""}${s.shows ? ` data-shows="${s.shows}"` : ""}><b>${html(s.title)}</b><span>${html(s.text)}</span></button></li>`,
  );
  const others = Object.entries(APPS).filter(([k]) => k !== page);
  const mark = OURS.get(a.mark)!;
  const guide = GUIDES[page];
  return (
    top(
      a.name,
      a.colours,
      came(`${tick}is now connected`, "on your island"),
      came("You can close this page, or see what to try first.", html(a.connect)),
      mark.svg,
      "",
      "",
      `<div class="open not"><a href="island://connect/${page}">Connect</a><span hidden>Nothing happened? <a href="/download">Get the newest island</a></span></div>${guide ? `<a class="new not" href="#guide">${guide.link}</a>` : ""}`,
    ) +
    `<section class="try" data-name="${a.name.replace(" Code", "").replace(" CLI", "")}" data-colour="${mark.colour}"><h2>${came("Try this first", "What you can do")}</h2><div><ul>${steps.join("")}</ul>` +
    `<div class="frame">${a.picture ? `<div class="shot"><img src="/pictures/${a.picture[0]}.webp" alt="${a.picture[1]}" width="${of[0]}" height="${of[1]}" /><i></i></div>` : ""}${a.steps.some((s) => s.shows) ? live() : ""}</div></div>` +
    `<p class="undo"><b>Changed your mind?</b> ${html(a.off)}</p></section>` +
    (guide ? guideOf(guide) : "") +
    `<section class="others-too"><h2>Connect more</h2><ul>${others.map(([k, o]) => `<li><a href="/app/${k}">${tile(o.name, o.mark)}${o.name}</a></li>`).join("")}<li><a href="/music">${tile("Media Player", "")}Music apps</a></li></ul></section>`
  );
}

const SETUP = "https://github.com/Bluejutzu/island/releases/latest/download/Island-Setup.exe";

export function apps() {
  const all = known();
  const some = (names: string[]) => names.map((n) => tile(n, all.find((k) => k.name === n)!.mark)).join("");
  const plays = all.filter((k) => k.kind !== "Tool");
  return (
    top("Every app", ["#ffc49a", "#8957e5", "#1f6feb", "#1ed760"], "your island gets along with", "Connect the ones you use. The rest work by themselves.") +
    `<section class="goes"><h2>Connect what you use</h2><p class="about">Each takes a minute, and this is what you get.</p>${live()}` +
    `<ul class="apps">${Object.entries(APPS)
      .map(
        ([k, a]) =>
          `<li><a href="/app/${k}" data-shows="${a.shows}" data-name="${a.name.replace(" Code", "").replace(" CLI", "")}" data-colour="${OURS.get(a.mark)!.colour}">${tile(a.name, a.mark)}<b>${a.name}</b><span>${a.about}</span></a></li>`,
      )
      .join("")}</ul></section>` +
    `<section class="itself"><h2>Works by itself</h2><div>` +
    `<a href="/music"><span class="pile">${some(["Apple Music", "YouTube Music", "TIDAL", "SoundCloud", "VLC", "Firefox"])}</span><b>Music and videos</b><span>${plays.length} apps and browsers we know of, and any other that shows up in Windows’ media controls.</span></a>` +
    `<a href="https://github.com/Bluejutzu/island#the-island-command"><span class="pile">${some(["npm", "Docker", "Python", "Rust", "Git", "Bun"])}</span><b>Your terminal</b><span>Put <code>island run</code> before a command, and the island says how long it takes and how it went.</span></a>` +
    `</div><p class="soon">More coming soon</p></section>`
  );
}

export function thanks() {
  const all = known();
  const pile = (names: string[]) => `<span class="pile">${names.map((n) => tile(n, all.find((k) => k.name === n)!.mark)).join("")}</span>`;
  return (
    top(
      "Thank you",
      ["#ffd4a3", "#ff9a66", "#ef5b58", "#c43d6b"],
      came("Island is in your downloads", "for having an island as your companion"),
      came(`Nothing there? <a href="${SETUP}">Download it again</a>`, "It lives at the top of your screen, and you never have to feed it."),
      "",
      "",
      // someone else each time, from ../src/apps.ts
      `<i class="who" style="--i: 10"></i>`,
    ) +
    `<section class="start came"><ol>` +
    `<li><b>Open Island-Setup.exe</b><span>It installs for you only, and needs no administrator.</span></li>` +
    `<li><b>Let Windows run it</b><span>Windows doesn’t know who made it. If it warns you, click <em>More info</em>, then <em>Run anyway</em>.</span></li>` +
    `<li><b>Look at the top of your screen</b><span>The island shows you around, and you choose how it looks.</span></li></ol></section>` +
    `<section class="itself next"><h2>Introduce it to your apps</h2><div>` +
    `<a href="/apps"><span class="pile">${Object.values(APPS).map((a) => tile(a.name, a.mark)).join("")}</span><b>Every app</b><span>${new Intl.ListFormat("en-GB").format(Object.values(APPS).map((a) => a.name))}.</span></a>` +
    `<a href="/music">${pile(["Apple Music", "YouTube Music", "TIDAL", "SoundCloud", "VLC", "Firefox"])}<b>Music and videos</b><span>Play something, and it’s there. Nothing to connect.</span></a>` +
    `</div></section>`
  );
}

/** The same below every page but the main one. */
export function footer() {
  const links = (name: string, all: [string, string][], more = "") =>
    `<nav aria-label="${name}">${all.map(([url, text]) => `<a href="${url}">${text}</a>`).join("")}${more}</nav>`;
  return (
    `<footer>` +
    links("Apps", [["/apps", "Every app"], ...Object.entries(APPS).map(([k, a]): [string, string] => [`/app/${k}`, a.name]), ["/music", "Music"]]) +
    links(
      "More",
      [
        ["/download", "Download"],
        ["/changelog", "What’s new"],
        ["https://github.com/Bluejutzu/island/issues/new/choose", "Something’s wrong?"],
        ["/legal/privacy", "Privacy"],
        ["/legal/licence", "Licence"],
        ["/legal/credits", "Credits"],
      ],
      "<!-- github -->",
    ) +
    `</footer>`
  );
}

export function music() {
  const all = known();
  const group = (kind: Kind, title: string, about: string) =>
    `<section><h2>${title}</h2><p class="about">${about}</p><ul class="apps">${all
      .filter((k) => k.kind === kind)
      .map((k) => `<li><button type="button" data-shows="song">${tile(k.name, k.mark)}<b>${safe(k.name)}</b>${kind === "Browser" ? "" : `<span>${safe(k.about)}</span>`}</button></li>`)
      .join("")}</ul></section>`;
  const player =
    `<div class="sound"><div hidden><button type="button">${icon("speaker", 22)}</button><input type="range" min="0" max="100" value="40" aria-label="Volume" />` +
    `<span><a></a> by <a></a>, <a></a></span></div></div>`;
  return (
    top("Music", ["#ffc49a", "#ff8a5c", "#1f7680", "#12383f"], "from wherever it plays", "Play something, and it’s on the island. There’s nothing to connect.", "", player) +
    `<div class="goes list">${live()}` +
    group("Music", "Music and podcasts", "Click one to see how its songs look.") +
    group("Video", "Films and series", "Pause, skip and change the volume without leaving what you do.") +
    group("Browser", "Browsers", "Videos and songs from any tab. You can also leave browsers out, under *Settings › Apps*.".replace(/\*(.+?)\*/, "<em>$1</em>")) +
    `</div><section class="full"><h2>Yours isn’t here?</h2><p>It most likely works too: the island shows whatever is in Windows’ own media controls. Only <a href="/app/spotify">Spotify</a> can do more once you connect it.</p></section>`
  );
}
