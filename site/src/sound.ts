// Plays the songs. They're made right here, a few notes ahead of time, so there's nothing
// to load and the bars move to what you really hear.

import { clamp, mix } from "./motion";
import type { Song } from "./songs";

const hertz = (note: number) => 440 * 2 ** ((note - 69) / 12);

export class Sound {
  private ctx?: AudioContext;
  private song?: Song;
  private bus!: GainNode;
  private wall!: BiquadFilterNode;
  private loud!: GainNode;
  private echo!: DelayNode;
  private hears!: AnalyserNode;
  private hiss!: AudioBuffer;
  private bins = new Uint8Array(256);
  private step = 0;
  private due = 0;
  private timer = 0;
  private volume = 0.5;
  private away = 0;

  private start() {
    if (this.ctx) return this.ctx;
    const c = (this.ctx = new AudioContext());
    this.bus = c.createGain();
    this.hears = c.createAnalyser();
    this.hears.fftSize = 512;
    this.hears.smoothingTimeConstant = 0.72;
    this.wall = c.createBiquadFilter();
    this.wall.frequency.value = 18000;
    this.loud = c.createGain();
    const press = c.createDynamicsCompressor();
    this.bus.connect(this.hears).connect(this.wall).connect(this.loud).connect(press);
    press.connect(c.destination);
    this.echo = c.createDelay(1);
    const again = c.createGain();
    again.gain.value = 0.34;
    this.echo.connect(again).connect(this.echo);
    this.echo.connect(this.bus);
    this.hiss = c.createBuffer(1, c.sampleRate * 0.2, c.sampleRate);
    const d = this.hiss.getChannelData(0);
    for (let i = 0; i < d.length; i++) d[i] = Math.random() * 2 - 1;
    this.level();
    return c;
  }

  play(song: Song) {
    const c = this.start();
    void c.resume();
    if (this.song !== song) this.step = 0;
    this.song = song;
    this.due = c.currentTime + 0.06;
    this.echo.delayTime.value = (60 / song.bpm) * 0.75;
    this.bus.gain.cancelScheduledValues(c.currentTime);
    this.bus.gain.setTargetAtTime(0.9, c.currentTime, 0.03);
    clearInterval(this.timer);
    this.timer = window.setInterval(() => this.ahead(), 50);
    this.ahead();
  }

  pause() {
    clearInterval(this.timer);
    if (this.ctx) this.bus.gain.setTargetAtTime(0, this.ctx.currentTime, 0.07);
  }

  /** `away` is how far you are from the screen: it gets quiet and dull, as through a wall. */
  set(volume: number, away: number) {
    if (volume === this.volume && away === this.away) return;
    this.volume = volume;
    this.away = away;
    if (this.ctx) this.level();
  }

  private level() {
    const now = this.ctx!.currentTime;
    this.loud.gain.setTargetAtTime(this.volume ** 1.6 * (1 - this.away) * 0.8, now, 0.04);
    this.wall.frequency.setTargetAtTime(mix(9.8, 5.6, clamp(this.away * 1.3)) ** 4.3, now, 0.05);
  }

  /** How high each of so many bars is, bass on the left. */
  heights(count: number) {
    if (!this.ctx) return null;
    this.hears.getByteFrequencyData(this.bins);
    return Array.from({ length: count }, (_, i) => {
      const from = Math.floor(1 + 90 * (i / count) ** 1.9);
      const to = Math.max(from + 1, Math.floor(1 + 90 * ((i + 1) / count) ** 1.9));
      let most = 0;
      for (let b = from; b < to; b++) most = Math.max(most, this.bins[b]);
      return clamp(((most / 255) * (0.9 + (0.7 * i) / count)) ** 1.7 * 1.25, 0.12, 1);
    });
  }

  private ahead() {
    const [c, s] = [this.ctx!, this.song!];
    const long = 60 / s.bpm / 4;
    while (this.due < c.currentTime + 0.25) {
      this.sixteenth(s, this.step, this.due, long);
      this.step++;
      // every second one comes a little late
      this.due += long * (this.step % 2 ? 1.12 : 0.88);
    }
  }

  private sixteenth(s: Song, step: number, at: number, long: number) {
    const i = step % 16;
    const chord = s.chords[Math.floor(step / 16) % s.chords.length];
    if (i === 0) {
      for (const n of chord.slice(1)) {
        this.tone("sawtooth", hertz(n), at, long * 17, 0.035, 0.5, 720, -5);
        this.tone("sawtooth", hertz(n), at, long * 17, 0.035, 0.5, 720, 6);
      }
    }
    if (i === 0 || i === 7 || i === 10)
      this.tone("triangle", hertz(chord[0] - 12), at, long * 3.4, 0.34, 0.012, 420);
    const note = s.pluck[i];
    // the first four bars leave room for the rest to come in
    if (note !== "." && step >= 16) {
      const up = Math.floor(step / 64) % 2 ? 12 : 0;
      this.tone("triangle", hertz(chord[+note] + 12 + up), at, 0.5, 0.13, 0.004, 3200, 0, true);
    }
    if (s.drums.kick[i] === "x") this.kick(at);
    if (step >= 32) {
      if (s.drums.hat[i] === "x") this.noise(at, 0.035, 0.05, 7500);
      if (s.drums.snap[i] === "x") this.noise(at, 0.12, 0.13, 1700);
    }
  }

  private tone(
    type: OscillatorType,
    f: number,
    at: number,
    long: number,
    loud: number,
    rises: number,
    dull: number,
    off = 0,
    echoes = false,
  ) {
    const c = this.ctx!;
    const [o, g, d] = [c.createOscillator(), c.createGain(), c.createBiquadFilter()];
    o.type = type;
    o.frequency.value = f;
    o.detune.value = off;
    d.frequency.value = dull;
    g.gain.setValueAtTime(0.0001, at);
    g.gain.linearRampToValueAtTime(loud, at + rises);
    g.gain.exponentialRampToValueAtTime(0.0001, at + long);
    o.connect(d).connect(g).connect(this.bus);
    if (echoes) g.connect(this.echo);
    o.start(at);
    o.stop(at + long + 0.05);
  }

  private kick(at: number) {
    const c = this.ctx!;
    const [o, g] = [c.createOscillator(), c.createGain()];
    o.frequency.setValueAtTime(120, at);
    o.frequency.exponentialRampToValueAtTime(42, at + 0.13);
    g.gain.setValueAtTime(0.5, at);
    g.gain.exponentialRampToValueAtTime(0.0001, at + 0.24);
    o.connect(g).connect(this.bus);
    o.start(at);
    o.stop(at + 0.26);
  }

  private noise(at: number, long: number, loud: number, above: number) {
    const c = this.ctx!;
    const [n, g, f] = [c.createBufferSource(), c.createGain(), c.createBiquadFilter()];
    n.buffer = this.hiss;
    f.type = "highpass";
    f.frequency.value = above;
    g.gain.setValueAtTime(loud, at);
    g.gain.exponentialRampToValueAtTime(0.0001, at + long);
    n.connect(f).connect(g).connect(this.bus);
    n.start(at);
    n.stop(at + long + 0.02);
  }
}
