// Everything others made that's in the program or on this website. The libraries come from
// THIRD-PARTY.txt, so a new one is on the page by itself.

import { ICONS, icon, type Icon } from "../src/icons.ts";
import { TRACKS } from "../src/tracks.ts";
import { WALLS } from "../src/walls.ts";
import { MARKS } from "./marks.ts";
import { id, link, read, safe } from "./text.ts";

interface Library {
  name: string;
  version?: string;
  kind: string;
  text: string;
}
interface Credit {
  name: string;
  url: string;
  mark: string;
  what: string;
  version?: string;
  /** Itself, and what it brings along. */
  with?: Library[];
  /** Its name and where to read it, or its words. */
  licence?: [name: string, url: string] | [name: string, text: string, "words"];
}

const [notices, ...blocks] = read("THIRD-PARTY.txt").split(/^={78}$/m);
const MIT = read("LICENSE").slice(read("LICENSE").indexOf("Permission is"));
const mit = (owner: string): Credit["licence"] => ["MIT", `Copyright (c) ${owner}\n\n${MIT}`, "words"];
const font = (name: string): Credit["licence"] => ["OFL 1.1", read(`site/node_modules/@fontsource-variable/${name}/LICENSE`), "words"];
const cc = (kind: string): Credit["licence"] => [`CC ${kind.toUpperCase().replace("/", " ")}`, `https://creativecommons.org/licenses/${kind}/`];

function kind(text: string) {
  if (text.includes("UNICODE LICENSE V3")) return "Unicode 3.0";
  if (text.includes("Altered source versions")) return "zlib";
  if (/Permission is hereby granted, free of\s+charge/.test(text)) {
    return /shall\s+be\s+included/.test(text) ? "MIT" : "MIT-0";
  }
  throw new Error(`Which licence is this? ${text.slice(0, 200)}`);
}

const crate = (name: string) => `https://crates.io/crates/${name}`;
const HELP_JSON = ["itoa", "serde_core", "zmij", "memchr", "indexmap", "equivalent", "hashbrown", "foldhash"];
const HELP_ZIP = ["flate2", "zlib-rs", "crc32fast", "typed-path", "constant_time_eq", "cfg-if", "getrandom", "zeroize"];

function libraries(): Credit[] {
  const all: Library[] = [];
  for (let i = 0; i < blocks.length; i += 2) {
    const text = blocks[i + 1].trim();
    for (const line of blocks[i].trim().split("\n")) {
      const [name, version] = line.split(/ (?=\d)/);
      all.push({ name, version, kind: kind(text), text });
    }
  }
  const take = (is: (name: string) => boolean) => {
    const found = all.filter((l) => is(l.name));
    found.forEach((l) => all.splice(all.indexOf(l), 1));
    return found;
  };
  const card = (name: string, url: string, mark: string, what: string, found: Library[]): Credit => {
    const own = found.find((l) => l.name === name);
    if (!own) throw new Error(`${name} isn't in THIRD-PARTY.txt any more`);
    return { name, url, mark, what, version: own.version, with: [own, ...found.filter((l) => l !== own)] };
  };
  return [
    card("Rust's standard library", "https://www.rust-lang.org", "rust", "What every program in Rust is built on.", take((n) => /Rust's/.test(n))),
    card("windows", crate("windows"), "windows", "How Island talks to Windows. Made by Microsoft.", take((n) => /^windows(-|$)/.test(n))),
    card("serde_json", crate("serde_json"), "braces", "Reads and writes JSON.", take((n) => n === "serde_json" || HELP_JSON.includes(n))),
    card("zip", crate("zip"), "box", "Zips what's on the shelf.", take((n) => n === "zip" || HELP_ZIP.includes(n))),
    ...all.map((l) => card(l.name, crate(l.name), "box", "", [l])),
    {
      name: "Inno Setup",
      url: "https://jrsoftware.org/isinfo.php",
      mark: "download",
      what: "Makes the installer. By Jordan Russell and Martijn Laan.",
      licence: ["Inno Setup License", "https://jrsoftware.org/files/is/license.txt"],
    },
  ];
}

const ICONS_AND_DATA: Credit[] = [
  {
    name: "Simple Icons",
    url: "https://simpleicons.org",
    mark: "simpleicons",
    what: "The shapes of nearly all marks, with dark colours made light.",
    licence: ["CC0 1.0", "https://creativecommons.org/publicdomain/zero/1.0/"],
  },
  {
    name: "Bootstrap Icons",
    url: "https://icons.getbootstrap.com",
    mark: "bootstrap",
    what: "The mark of ChatGPT.",
    licence: mit("2019-2024 The Bootstrap Authors"),
  },
  { name: "Git", url: "https://git-scm.com/community/logos", mark: "git", what: "Its mark, by Jason Long.", licence: cc("by/3.0") },
  {
    name: "Rust",
    url: "https://www.rust-lang.org/policies/media-guide",
    mark: "rust",
    what: "Its mark, by the Rust Foundation.",
    licence: cc("by-sa/4.0"),
  },
  { name: "Vivaldi", url: "https://vivaldi.com/press", mark: "vivaldi", what: "Its mark, by Vivaldi Technologies.", licence: cc("by/4.0") },
  { name: "Yarn", url: "https://github.com/yarnpkg/assets", mark: "yarn", what: "Its mark, by the Yarn contributors.", licence: cc("by/4.0") },
  { name: "Deno", url: "https://github.com/denoland/docs", mark: "deno", what: "Its mark, by the Deno authors.", licence: mit("2018-2024 the Deno authors") },
  {
    name: "Pierre’s theme",
    url: "https://github.com/pierrecomputer/theme",
    mark: "pipette",
    what: "The colours of changes on GitHub, which also look much like in Pierre’s Diffs.",
    licence: mit("2026 The Pierre Computer Company"),
  },
  { name: "GeoNames", url: "https://www.geonames.org", mark: "place", what: "The towns for the weather and the calendar, those with 5000 people or more.", licence: cc("by/4.0") },
  {
    name: "Unicode CLDR",
    url: "https://cldr.unicode.org",
    mark: "unicode",
    what: "Which of Windows’ time zones a town is in.",
    licence: ["Unicode 3.0", "https://www.unicode.org/license.txt"],
  },
];

const SITES: Credit[] = [
  { name: "Open-Meteo", url: "https://open-meteo.com", mark: "sun", what: "The weather.", licence: cc("by/4.0") },
  { name: "Copernicus Atmosphere Monitoring Service", url: "https://atmosphere.copernicus.eu", mark: "sun", what: "The air quality at Open-Meteo." },
  { name: "OpenStreetMap", url: "https://www.openstreetmap.org/copyright", mark: "place", what: "The maps in the calendar, by its contributors.", licence: ["ODbL 1.0", "https://opendatacommons.org/licenses/odbl/1-0/"] },
  { name: "European Central Bank", url: "https://www.ecb.europa.eu/stats/policy_and_exchange_rates/euro_reference_exchange_rates/html/index.en.html", mark: "trend", what: "The exchange rates in the quick bar." },
  { name: "LRCLIB", url: "https://lrclib.net", mark: "mic", what: "Lyrics, and when each line is sung." },
  { name: "Lastwave Lyrics", url: "https://clashgram.org", mark: "music", what: "Lyrics, and when each word is sung." },
  { name: "Deezer", url: "https://www.deezer.com", mark: "deezer", what: "Songs, albums and artists, with their pictures." },
  { name: "Wikipedia", url: "https://www.wikipedia.org", mark: "wikipedia", what: "What’s written about them.", licence: cc("by-sa/4.0") },
  { name: "Kworb", url: "https://kworb.net", mark: "trend", what: "How often songs were streamed." },
  { name: "Spotify", url: "https://www.spotify.com", mark: "spotify", what: "Which song is next." },
  { name: "Genius", url: "https://genius.com", mark: "genius", what: "What a song is about, in your browser." },
  { name: "Google Calendar", url: "https://calendar.google.com", mark: "googlecalendar", what: "Your events, if you connect it." },
  { name: "Microsoft", url: "https://outlook.live.com", mark: "microsoft", what: "Your Outlook events and To Do tasks, if you connect them." },
  { name: "GitHub", url: "https://github.com", mark: "github", what: "Updates, and your repositories if you connect it." },
  { name: "GitLab", url: "https://gitlab.com", mark: "gitlab", what: "Your to-do list, if you connect it." },
  { name: "Twitch", url: "https://www.twitch.tv", mark: "twitch", what: "Who’s live of those you follow, if you connect it." },
  { name: "ntfy", url: "https://ntfy.sh", mark: "ntfy", what: "Messages sent to your topics, if you connect it." },
];

const MUSIC: Credit[] = TRACKS.map((t) => ({
  name: t.title,
  url: t.url,
  mark: "music",
  what: `By ${t.by}. Plays on the page about music, smaller and quieter than the original.`,
  licence: cc(t.licence),
}));

const TOOLS: Credit[] = [
  { name: "Vite", url: "https://vite.dev", mark: "vite", what: "Puts the pages together.", licence: ["MIT", "https://github.com/vitejs/vite/blob/main/LICENSE"] },
  {
    name: "TypeScript",
    url: "https://www.typescriptlang.org",
    mark: "typescript",
    what: "What the pages are written in.",
    licence: ["Apache 2.0", "https://github.com/microsoft/TypeScript/blob/main/LICENSE.txt"],
  },
  { name: "Vercel", url: "https://vercel.com", mark: "vercel", what: "Hosts it." },
];

const draw = (size: number, shape: string) => `<svg viewBox="0 0 ${size} ${size}" fill="currentColor" aria-hidden="true">${shape}</svg>`;

/** The marks the island itself has, by name. */
export const OURS = new Map(
  read("assets/marks.txt")
    .split("\n")
    .filter((l) => l && !l.startsWith("#"))
    .map((l) => l.split("|"))
    .map(([name, colour, , , shape]) => [name, { colour: `#${colour}`, svg: draw(24, `<path d="${shape}"/>`) }]),
);
function mark(name: string) {
  if (OURS.has(name)) return OURS.get(name)!;
  if (name in MARKS) return { colour: MARKS[name][1], svg: draw(MARKS[name][0], MARKS[name][2]) };
  if (name in ICONS) return { colour: { sun: "#ffc83d", mic: "#ff8a5c", music: "#ff6f91" }[name] ?? "#ffc48c", svg: icon(name as Icon) };
  throw new Error(`No mark called ${name}`);
}

/** The words of a licence, without the line breaks of a text file. */
const words = (text: string) =>
  text
    .replace(/^-{5,}$/gm, "")
    .split(/\n\s*\n/)
    .filter((p) => p.trim())
    .map((p) => `<p>${safe(p.trim().replace(/\s*\n\s*/g, " "))}</p>`)
    .join("");

const nice = (name: string) => name.replace(/, in Rust's.*/, "").replace("'", "’");
const list = (all: string[]) => new Intl.ListFormat("en-GB").format([...new Set(all)]);

/** A button that opens the words of the licences, or a link to them. */
function licence(c: Credit) {
  const texts = new Map<string, string[]>();
  c.with?.forEach((l) => texts.set(l.text, [...(texts.get(l.text) ?? []), nice(l.name)]));
  if (c.licence?.[2]) texts.set(c.licence[1], [c.name]);
  if (!texts.size) return c.licence ? `<a class="kind" href="${c.licence[1]}">${c.licence[0]}</a>` : "";
  const box = `words-${id(c.name)}`;
  const names = c.with ? list(c.with.map((l) => l.kind)) : c.licence![0];
  return (
    `<button type="button" class="kind" popovertarget="${box}" aria-label="${names}, read the licence of ${nice(c.name)}">${names}</button>` +
    `<div popover id="${box}" class="terms-of"><button type="button" class="shut" popovertarget="${box}" popovertargetaction="hide" aria-label="Close">${icon("close")}</button>` +
    [...texts].map(([text, who]) => `<h4>${safe(list(who))}</h4>${words(text)}`).join("") +
    `</div>`
  );
}

function card(c: Credit) {
  const { colour, svg } = mark(c.mark);
  const more = c.with?.slice(1) ?? [];
  return (
    `<article class="card" style="--c: ${colour}"><span class="tile">${svg}</span><div>` +
    `<h3>${link(c.url, nice(c.name))}${c.version ? `<small>${c.version}</small>` : ""}</h3>${c.what && `<p>${safe(c.what)}</p>`}` +
    (more.length
      ? `<ul aria-label="Comes with">${more
          .map((l) => {
            const name = nice(l.name);
            const url = name.startsWith("Unicode") ? "https://www.unicode.org" : crate(name);
            return `<li><a href="${url}"${l.version ? ` title="${l.version}"` : ""}>${safe(name)}</a></li>`;
          })
          .join("")}</ul>`
      : "") +
    `${licence(c)}</div></article>`
  );
}

const part = (name: string, about: string, body: string) =>
  `<section id="${id(name)}"><h2>${name}</h2><p class="about">${about}</p>${body}</section>`;
const cards = (all: Credit[], look = "") => `<div class="cards ${look}">${all.map(card).join("")}</div>`;

/** The fonts as they look, and some of the icons. */
function samples() {
  const one = (c: Omit<Credit, "mark">, colour: string, look: string, sample: string) =>
    `<article class="card font" style="--c: ${colour}"><span class="sample ${look}" aria-hidden="true">${sample}</span><div><h3>${link(c.url, c.name)}</h3><p>${c.what}</p>${licence(c as Credit)}</div></article>`;
  const shown: Icon[] = ["music", "shelf", "clock", "sun", "mic", "calendar", "headphones", "battery"];
  return (
    `<div class="cards">` +
    one(
      { name: "Parkinsans", url: "https://github.com/redstonedesign/parkinsans", what: "The font of the headings.", licence: font("parkinsans") },
      "#ff8a5c",
      "head",
      "Aa",
    ) +
    one({ name: "Geist", url: "https://vercel.com/font", what: "The font of everything else.", licence: font("geist") }, "#ffc48c", "", "Aa") +
    one(
      {
        name: "Fluent System Icons",
        url: "https://github.com/microsoft/fluentui-system-icons",
        what: "The icons on the island in your browser. Made by Microsoft.",
        licence: mit("2020 Microsoft Corporation"),
      },
      "#3fa9ff",
      "few",
      shown.map((n) => icon(n)).join(""),
    ) +
    `</div>`
  );
}

export function credits() {
  const page =
    `<div class="lead"><h1>Credits</h1><p class="big">Island stands on what others made.</p><p>These are the libraries, icons, fonts, pictures and sites it uses. Click a name to see where it’s from, or a licence to read it.</p></div>` +
    `<div class="credits">` +
    part("In the program", "Island is written in Rust, with as few libraries as possible.", cards(libraries(), "two")) +
    part(
      "Icons and data",
      "The marks of apps and sites belong to their owners, and stand for them only.",
      `<div class="marks" aria-hidden="true">${[...OURS.values()].map((m) => `<span style="color: ${m.colour}">${m.svg}</span>`).join("")}</div>` +
        cards(ICONS_AND_DATA),
    ) +
    part(
      "Where answers come from",
      `Island asks these sites, most of them only once you use what needs them. What each one gets to see is under <a href="/legal/privacy#what-goes-over-the">Privacy</a>.`,
      cards(SITES),
    ) +
    part(
      "On this website",
      `The wallpapers are from Unsplash, free to use under <a href="https://unsplash.com/license">its licence</a>. Thank you to everyone who made one.`,
      `<div class="walls" id="wallpapers">${WALLS.map(
        (w, n) => `<a href="${w.url}"><img src="/walls/${n}-m.avif" alt="" width="1920" height="1200" loading="lazy" /><span>${w.by}</span></a>`,
      ).join("")}</div>` +
        samples() +
        cards(MUSIC) +
        cards(TOOLS),
    ) +
    "</div>";
  // whoever is added to the notices has to be added here as well
  const missing = notices.match(/https:\/\/[^\s,]+[^\s,.]/g)!.filter((url) => !page.includes(url));
  if (missing.length) throw new Error(`Not on the credits page yet: ${missing.join(", ")}`);
  return page;
}
