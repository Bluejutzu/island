// Every version there is, as GitHub has them.

export interface Release {
  tag: string;
  url: string;
  day: string;
  /** Of the installer, in bytes. */
  size: number;
  changes: { title: string; text: string }[];
}

interface Raw {
  tag_name: string;
  html_url: string;
  published_at: string;
  body: string | null;
  draft: boolean;
  prerelease: boolean;
  assets: { name: string; size: number }[];
}

export async function releases(): Promise<Release[]> {
  const r = await fetch("https://api.github.com/repos/Bluejutzu/island/releases?per_page=100");
  if (!r.ok) throw new Error(`${r.status}`);
  return ((await r.json()) as Raw[])
    .filter((v) => !v.draft && !v.prerelease)
    .map((v) => ({
      tag: v.tag_name,
      url: v.html_url,
      day: new Date(v.published_at).toLocaleDateString("en-GB", { day: "numeric", month: "long", year: "numeric" }),
      size: v.assets.find((a) => a.name === "Island-Setup.exe")?.size ?? 0,
      changes: changes(v.body ?? ""),
    }));
}

/** The notes are a list of `- **What's new.** More about it.`, the first ones without the bold
 *  part, and how to install it. */
function changes(body: string) {
  return body
    .replaceAll("\r", "")
    .split(/^## /m)
    .filter((part) => !part.startsWith("Install"))
    .join("")
    .split(/^- /m)
    .slice(1)
    .map((c) => {
      const one = c.split("\n\n")[0].trim();
      const [, title, text] = one.match(/^\*\*(.+?)\*\*[.,:]?\s*([\s\S]*)$/) ?? [, one, ""];
      return { title: bare(title ?? "").replace(/[.,:]$/, ""), text: text ?? "" };
    });
}

const bare = (md: string) => md.replace(/[*`]|<\/?kbd>/g, "").replace(/\[(.+?)\]\(.+?\)/g, "$1");
export const words = (v: Release) => `${v.tag} ${v.day} ${v.changes.map((c) => `${c.title} ${bare(c.text)}`).join(" ")}`.toLowerCase();

const safe = (s: string) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");

/** The little of Markdown that's in there. Everything else stays text. */
export const html = (md: string) =>
  safe(md)
    .replace(/&lt;(\/?)kbd&gt;/g, "<$1kbd>")
    .replace(/\[([^\]]+)\]\((https:\/\/[^\s)]+)\)/g, '<a href="$2">$1</a>')
    .replace(/`([^`]+)`/g, "<code>$1</code>")
    .replace(/\*\*([^*]+)\*\*/g, "<b>$1</b>")
    .replace(/\*([^*]+)\*/g, "<em>$1</em>");
