// The privacy page and the licence, made from the files of the project when the site is built, so
// there's only one version of each.

import { credits } from "./credits.ts";
import { id, read, safe } from "./text.ts";

/** What this website itself does, which the program's page can't know. */
const SITE: [string, string][] = [
  [
    "This website",
    "It sets no cookies and counts nobody. Your browser remembers which wallpaper you saw last, so the next one is another, and whether you turned off the building animation at the bottom. Vercel, who hosts it, sees your IP address, as any site does.",
  ],
  [
    "The download page",
    "Your browser asks api.github.com for the list of versions, so GitHub sees your IP address. The installer comes from GitHub through this website, which lets the button show how far it is.",
  ],
];

const HOSTS = /\b(?:[a-z0-9-]+\.)+(?:com|org|net|co|dev)\b/g;

function item([name, text]: [string, string], online: boolean) {
  const hosts = online ? [...new Set(text.match(HOSTS))] : [];
  // when it does that at all is what people look for
  const said = safe(text).replace(/^(Only[^:.,]*)/, "<strong>$1</strong>");
  return `<article><h3>${safe(name)}</h3><div><p>${said}</p>${
    hosts.length ? `<ul aria-label="Sites it talks to">${hosts.map((h) => `<li>${h}</li>`).join("")}</ul>` : ""
  }</div></article>`;
}

function privacy() {
  const [top, ...rest] = read("PRIVACY.md").split(/^## /m);
  const lead = top.split("\n").filter((l) => l && !l.startsWith("#"))[0];
  const [first, second, ...more] = lead.split(/(?<=\.) /);
  const parts = rest.map((p) => ({
    name: p.split("\n")[0],
    items: [...p.matchAll(/^- \*\*(.+?)\*\*: (.+)$/gm)].map((m) => [m[1], m[2]] as [string, string]),
  }));
  if (parts.length < 3 || parts.some((p) => !p.items.length)) throw new Error("PRIVACY.md looks different than it did");
  parts.push({ name: "What this website does", items: SITE });
  return (
    `<div class="lead"><h1>Privacy</h1><p class="big">${safe(first)}</p><p>${safe([second, ...more].join(" "))}</p></div>` +
    `<div class="split"><nav class="on-page" aria-label="On this page">${parts.map((p) => `<a href="#${id(p.name)}">${safe(p.name)}</a>`).join("")}</nav><div>` +
    parts
      .map((p, i) => `<section id="${id(p.name)}"><h2>${safe(p.name)}</h2>${p.items.map((t) => item(t, i >= 2)).join("")}</section>`)
      .join("") +
    "</div></div>"
  );
}

function licence() {
  const [name, , owner, , ...text] = read("LICENSE").trim().split("\n");
  if (name !== "MIT License") throw new Error("The licence isn't the MIT one any more");
  const body = text.join("\n").split("\n\n").map((p) => `<p>${safe(p.replaceAll("\n", " "))}</p>`);
  return (
    `<div class="lead"><h1>Licence</h1><p class="big">Use it, change it, pass it on, even sell it.</p><p>Island is open source under the MIT licence. This is the short version, and the one below is the one that counts.</p></div>` +
    `<div class="terms"><div><h2>You can</h2><p>Do what you like with the program and its source, for yourself or at work, for free.</p></div>` +
    `<div><h2>You need to</h2><p>Keep the copyright and the text below with every copy, or large part of it.</p></div>` +
    `<div><h2>You don’t get</h2><p>A warranty. If something goes wrong, nobody here is liable for it.</p></div></div>` +
    `<section class="full"><h2>${name}</h2><p>${safe(owner)}</p>${body.join("")}</section>` +
    `<p class="others">What Island is built with has licences of its own, all listed under <a href="/legal/credits">Credits</a>. Windows belongs to Microsoft.</p>`
  );
}

export const legal = (page: string) => (page === "privacy" ? privacy() : page === "licence" ? licence() : credits());
