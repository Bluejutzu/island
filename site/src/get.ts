// Getting the installer, with progress that's real, and what to do for someone who can't use it.

export const SETUP =
  "https://github.com/Bluejutzu/island/releases/latest/download/Island-Setup.exe";
export const ON_WINDOWS = /Windows/.test(navigator.userAgent);

export type Got = "no" | "loading" | "yes";

/** One download at a time. `part` is how much of it is here, from 0 to 1. */
export class Setup {
  got: Got = "no";
  part = 0;
  bytes = 0;
  size = 0;

  constructor(private changed: () => void = () => {}) {}

  async get() {
    if (this.got === "loading") return;
    [this.got, this.part, this.bytes, this.size] = ["loading", 0, 0, 0];
    this.changed();
    try {
      const r = await fetch("/api/setup");
      this.size = +(r.headers.get("x-size") ?? 0);
      if (!r.ok || !r.body || !this.size) throw new Error(`${r.status}`);
      const parts: BlobPart[] = [];
      const reader = r.body.getReader();
      for (let one = await reader.read(); !one.done; one = await reader.read()) {
        parts.push(one.value as BlobPart);
        this.bytes += one.value.length;
        this.part = Math.min(1, this.bytes / this.size);
        this.changed();
      }
      if (this.bytes !== this.size) throw new Error("cut off");
      const a = document.createElement("a");
      a.href = URL.createObjectURL(new Blob(parts, { type: "application/octet-stream" }));
      a.download = "Island-Setup.exe";
      a.click();
      setTimeout(() => URL.revokeObjectURL(a.href), 60_000);
    } catch {
      // the browser gets it from GitHub by itself then, and shows how far it is
      location.href = "/thank-you#get";
      return;
    }
    [this.got, this.part] = ["yes", 1];
    this.changed();
    // a moment to see that it's here
    setTimeout(() => (location.href = "/thank-you#done"), 1500);
  }
}

/** The installer is no use on a phone or a Mac, the link is. */
export async function send() {
  const url = `${location.origin}/download`;
  if (navigator.share) await navigator.share({ title: "Island for Windows", url }).catch(() => {});
  else await navigator.clipboard?.writeText(url);
}

/** A click that wants a new tab, or the link itself, gets it. */
export const plain = (e: MouseEvent) => !(e.ctrlKey || e.metaKey || e.shiftKey || e.altKey || e.button);

export const mega = (bytes: number) => (bytes / 1e6).toFixed(1);
