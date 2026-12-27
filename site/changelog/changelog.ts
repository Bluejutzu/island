// The page with what's new in each version, made from CHANGELOG.md when the site is built.

import { read, safe, size } from "../legal/text.ts";
import { html } from "../src/releases.ts";

const KINDS = ["New", "Improved", "Fixed"];

function item(text: string, version: string) {
  const [first, ...more] = text.trim().split("\n\n");
  const [, title, rest] = first.replace(/\n\s*/g, " ").match(/^\*\*(.+?)\*\*[,:]?\s*(.*)$/) ?? [];
  if (!title) throw new Error(`${version} in CHANGELOG.md: "${first}" doesn't start with what it is in bold`);
  let small = false;
  const pictures = more.map((p) => {
    const [, alt, name] = p.trim().match(/^!\[(.+)\]\(docs\/([\w-]+)\.webp\)$/) ?? [];
    if (!name) throw new Error(`${version} in CHANGELOG.md: "${p.trim()}" isn't a picture in docs`);
    const [wide, high] = size(`site/public/pictures/${name}.webp`);
    small ||= wide < 1200;
    return `<img src="/pictures/${name}.webp" alt="${safe(alt)}" width="${wide}" height="${high}" loading="lazy" />`;
  });
  // some go on in the same sentence, others have a title of their own
  const own = /[.!?]$/.test(title);
  return `<li${pictures.length ? ` class="seen${small ? " beside" : ""}"` : ""}><h4>${html(own ? title.replace(/\.$/, "") : title.replace(/[,:]$/, ""))}</h4>${rest && `<p>${html(own ? rest : rest[0].toUpperCase() + rest.slice(1))}</p>`}${pictures.join("")}</li>`;
}

function version(part: string) {
  const [head, ...lines] = part.split("\n");
  const [name, day] = head.split(", ");
  const [intro, ...kinds] = lines.join("\n").split(/^### /m);
  const groups = kinds.map((k) => {
    const [kind, ...all] = k.split("\n");
    if (!KINDS.includes(kind)) throw new Error(`${name} in CHANGELOG.md: "${kind}" isn't one of ${KINDS.join(", ")}`);
    const items = all.join("\n").split(/^- /m).slice(1);
    return `<div class="sort ${kind.toLowerCase()}"><h3>${kind}</h3><ul>${items.map((i) => item(i, name)).join("")}</ul></div>`;
  });
  if (/^- /m.test(intro)) throw new Error(`${name} in CHANGELOG.md: say if it's ${KINDS.join(", ")}`);
  return { name, day, intro: intro.trim().replaceAll("\n", " "), groups };
}

export function changelog() {
  const all = read("CHANGELOG.md").split(/^## /m).slice(1).map(version);
  const out = all.filter((v) => v.name !== "Next");
  if (!out.length || out.some((v) => !v.day || !v.groups.length)) throw new Error("CHANGELOG.md looks different than it did");
  return (
    `<div class="lead"><h1>What’s new</h1><p class="big">Every version of Island, and what you’ll notice in it.</p></div>` +
    `<div class="split versions"><nav class="on-page" aria-label="Versions">${out.map((v) => `<a href="#${v.name}">${v.name}</a>`).join("")}</nav><div>` +
    out
      .map(
        (v, i) =>
          `<section id="${v.name}"><header><h2><a href="#${v.name}">${v.name}</a></h2><p>${v.day}${v.name.endsWith(".0") && i < out.length - 1 ? "<b>Big update</b>" : ""}</p>` +
          (i ? `<a class="quiet" href="https://github.com/Bluejutzu/island/releases/tag/v${v.name}">Get this version</a>` : `<a class="quiet" href="/download">Download</a>`) +
          `</header><p class="intro">${html(v.intro)}</p>${v.groups.join("")}</section>`,
      )
      .join("") +
    "</div></div>"
  );
}
