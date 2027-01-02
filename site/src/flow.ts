// The song's colours, flowing slowly behind it. From ../../src/shape/flow.rs.

import { clamp, mix, smooth } from "./motion";

export type Colour = [number, number, number];
export type Palette = [Colour, Colour, Colour, Colour];

/** The island's own colour. */
const BLACK: Colour = [0.04, 0.04, 0.043];
/** The most light the colours give, so white text always reads well on them. */
const BRIGHT = 0.15;
/** One pixel stands for this many units. */
const COARSE = 5;

export const css = ([r, g, b]: Colour, a = 1) =>
  `rgb(${Math.round(r * 255)} ${Math.round(g * 255)} ${Math.round(b * 255)} / ${a})`;

const given = (c: Colour) => {
  const [r, g, b] = c.map((v) => ((v + 0.055) / 1.055) ** 2.4);
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};

function calmed(c: Colour): Colour {
  const grey = (c[0] + c[1] + c[2]) / 3;
  const v = c.map((x) => clamp(grey + (x - grey) * 1.5)) as Colour;
  const by = 0.85 * Math.min(1, BRIGHT / Math.max(0.001, given(v))) ** (1 / 2.4);
  return v.map((x) => x * by) as Colour;
}

const HOME = [
  [0.1, 0.8],
  [0.42, 0.45],
  [0.7, 0.9],
  [0.95, 0.4],
];

export class Flow {
  private now: Palette | null = null;
  private image: ImageData | null = null;
  private g: CanvasRenderingContext2D;

  constructor(private canvas: HTMLCanvasElement) {
    this.g = canvas.getContext("2d")!;
  }

  /** Colours run into those of the next song rather than switching. */
  draw(to: Palette, width: number, height: number, time: number, seen: number, dt: number) {
    const by = this.now ? 1 - Math.exp(-dt / 0.28) : 1;
    const was = this.now ?? to;
    this.now = to.map((c, i) => c.map((v, k) => mix(was[i][k], v, by))) as Palette;
    const colours = this.now.map(calmed);
    const across = clamp(Math.ceil(width / COARSE), 4, 200);
    const down = clamp(Math.ceil(height / COARSE), 4, 200);
    if (this.canvas.width !== across || this.canvas.height !== down) {
      this.canvas.width = across;
      this.canvas.height = down;
      this.image = null;
    }
    this.image ??= this.g.createImageData(across, down);
    const out = this.image.data;
    const spots = HOME.map(([x, y], i) => [
      x + 0.2 * Math.sin(time * (0.23 + 0.05 * i) + 1.9 * i),
      y + 0.3 * Math.cos(time * (0.31 - 0.04 * i) + 2.6 * i),
    ]);
    let at = 0;
    for (let y = 0; y < down; y++) {
      const v = (y + 0.5) / down;
      for (let x = 0; x < across; x++) {
        const u = (x + 0.5) / across;
        const far = (x + 0.5) * COARSE;
        const wave = Math.sin(far * 0.021 + time * 0.55) + 0.6 * Math.sin(far * 0.047 - time * 0.38);
        const edge = 0.3 + 0.048 * wave;
        const lit = seen * smooth(edge - 0.2, edge + 0.4, v);
        let [r, g, b, weight] = [0, 0, 0, 0];
        for (let i = 0; i < 4; i++) {
          const w = Math.exp(-((u - spots[i][0]) ** 2 * 16 + (v - spots[i][1]) ** 2 * 3)) + 1e-4;
          weight += w;
          r += colours[i][0] * w;
          g += colours[i][1] * w;
          b += colours[i][2] * w;
        }
        out[at++] = mix(BLACK[0], r / weight, lit) * 255;
        out[at++] = mix(BLACK[1], g / weight, lit) * 255;
        out[at++] = mix(BLACK[2], b / weight, lit) * 255;
        out[at++] = 255;
      }
    }
    this.g.putImageData(this.image, 0, 0);
  }
}
