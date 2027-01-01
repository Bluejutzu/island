// A song behind the page about music. It goes on without a sound until someone turns that on, and
// only then is it downloaded. Until then the bars follow a small file that says how high they are.

import { clamp, mix } from "./motion";
import { A_SECOND, BARS, TRACKS } from "./tracks";

export class Sound {
  private audio = new Audio();
  private button: HTMLButtonElement;
  private slider: HTMLInputElement;
  private track = Math.floor(Math.random() * TRACKS.length);
  private bars?: Uint8Array;
  private at = 0;
  private on = false;
  private loud = 0;

  constructor(private el: HTMLElement) {
    this.button = el.querySelector("button")!;
    this.slider = el.querySelector("input")!;
    this.button.onclick = () => {
      if (!this.on && !+this.slider.value) this.slider.value = "40";
      this.turn(!this.on);
    };
    this.slider.oninput = () => this.turn(+this.slider.value > 0);
    this.audio.preload = "none";
    this.audio.onended = () => this.start(this.track + 1);
    // iPhones only listen to their own buttons
    this.audio.volume = 0;
    this.slider.hidden = this.audio.volume !== 0;
    this.start(this.track);
    this.turn(false);
    el.hidden = false;
  }

  private start(track: number) {
    this.track = track % TRACKS.length;
    const { file, title, url, by, home, licence, from } = TRACKS[this.track];
    this.at = from;
    this.bars = undefined;
    fetch(`/songs/${file}.bars`)
      .then((r) => (r.ok ? r.arrayBuffer() : Promise.reject(r.status)))
      .then((b) => file === TRACKS[this.track].file && (this.bars = new Uint8Array(b)))
      .catch(() => {});
    const links: [string, string][] = [
      [title, url],
      [by, home],
      [`CC ${licence.toUpperCase().replace("/", " ")}`, `https://creativecommons.org/licenses/${licence}/`],
    ];
    this.el.querySelectorAll("a").forEach((a, i) => ([a.textContent, a.href] = links[i]));
    this.audio.src = `/songs/${file}.mp3`;
    if (this.on) this.play();
  }

  private play() {
    this.audio.currentTime = this.at;
    this.audio.play().catch((e: Error) => e.name !== "AbortError" && this.turn(false));
  }

  private turn(on: boolean) {
    if (on && !this.on && this.audio.paused) this.play();
    this.on = on;
    this.el.classList.toggle("on", on);
    this.button.ariaLabel = this.button.title = on ? "Mute" : "Turn the sound on";
    this.slider.style.setProperty("--v", `${this.slider.value}%`);
  }

  /** `away` is when what it belongs to is out of sight. */
  frame(dt: number, away: boolean) {
    this.el.classList.toggle("away", this.on && away);
    const heard = !this.audio.paused && this.audio.readyState > 2;
    this.at = heard ? this.audio.currentTime : this.at + dt;
    if (this.at > TRACKS[this.track].till) this.start(this.track + 1);

    // half of it should sound half as loud
    const to = this.on ? (+this.slider.value / 100) ** 2 : 0;
    this.loud = mix(this.loud, to, 1 - Math.exp(-dt * 9));
    this.audio.volume = clamp(this.loud);
    if (!this.on && this.loud < 0.002) this.audio.pause();
  }

  /** How high a bar is right now, from 0 to 1. */
  high(bar: number) {
    if (!this.bars) return 0;
    const row = Math.floor(this.at * A_SECOND);
    const one = (r: number) => (this.bars![r * BARS + bar] ?? 0) / 255;
    return mix(one(row), one(row + 1), this.at * A_SECOND - row);
  }
}
