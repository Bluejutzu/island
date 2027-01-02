// What a cursor looks like for what it's doing. The arrow is the tour's own, from ../../src/win/draw/ink.rs,
// and the others are drawn like it.

export type Kind = "arrow" | "text" | "cross" | "hand" | "fist" | "updown" | "wide" | "corner";

interface Shape {
  d: string;
  /** What clicks, in the same units. */
  tip: [number, number];
  /** Only a line, with nothing to fill. */
  line?: boolean;
  /** Which way it points. Without, it never turns. */
  points?: number;
  /** Drawn onto it. */
  folds?: string;
}

const SHAPES: Record<Kind, Shape> = {
  arrow: { d: "M1 1 7 18.500 10 10.500 18 7.500z", tip: [0, 0], points: Math.PI * -0.75 },
  text: { d: "M8 3.500c2.200 0 4 .8 4 3v11c0 2.200-1.800 3-4 3M16 3.500c-2.200 0-4 .8-4 3v11c0 2.200 1.800 3 4 3", tip: [12, 12], line: true },
  cross: { d: "M12 3v18M3 12h18", tip: [12, 12], line: true },
  updown: { d: "M12 3v18M7.500 7.500 12 3l4.500 4.500M7.500 16.500 12 21l4.500-4.500", tip: [12, 12], line: true },
  wide: { d: "M3 12h18M7.500 7.500 3 12l4.500 4.500M16.500 7.500 21 12l-4.500 4.500", tip: [12, 12], line: true },
  corner: { d: "M5.500 5.500l13 13M5.500 12V5.500H12M18.500 12v6.500H12", tip: [12, 12], line: true },
  hand: {
    d: "M7.200 4.100a2.050 2.050 0 0 1 4.100 0v5a1.900 1.900 0 0 1 3.300 .6a1.850 1.850 0 0 1 3.200 .8a1.700 1.700 0 0 1 2.700 1.400v3.600a6 6 0 0 1-6 6h-1.600a5.500 5.500 0 0 1-4.400-2.200l-5-6.300a1.750 1.750 0 0 1 2.500-2.400l1.200 1z",
    tip: [9.25, 2],
    folds: "M11.300 9.600v2.700M14.600 10.200v2.400M17.800 11v2",
    points: Math.PI * -0.5,
  },
  fist: {
    d: "M5.700 9.300a1.900 1.900 0 0 1 3.300-1.500a2 2 0 0 1 3.500-.3a2 2 0 0 1 3.500.6a1.900 1.900 0 0 1 3.300 1.400v4.700a6 6 0 0 1-6 6h-2.200a5 5 0 0 1-4.100-2.100l-2.700-3.700a1.700 1.700 0 0 1 1.400-2.700z",
    tip: [12, 12],
    folds: "M9 8.700v2.300M12.500 8.300v2.700M16 8.900v2.100",
  },
};

/** How it's turned when it just points as usual. */
export const usual = (kind: Kind) => SHAPES[kind].points ?? SHAPES.arrow.points!;

export class Look {
  kind: Kind = "arrow";
  private all = new Map<Kind, SVGSVGElement>();

  constructor(private el: HTMLElement, colour: string) {
    for (const [kind, { d, tip, line, folds }] of Object.entries(SHAPES) as [Kind, Shape][]) {
      const at = tip.map((v) => `${v * 1.3}px`);
      const path = (c: string, w: number) => `<path d="${d}" fill="${line ? "none" : c}" stroke="${c}" stroke-width="${w}" stroke-linejoin="round" stroke-linecap="round"/>`;
      el.insertAdjacentHTML(
        "beforeend",
        `<svg width="31.2" height="31.2" viewBox="0 0 24 24" style="left:-${at[0]};top:-${at[1]};transform-origin:${at.join(" ")}">${path("#fff", line ? 5.4 : 5)}${path(colour, line ? 2.4 : 2)}${folds ? `<path d="${folds}" stroke="rgb(0 0 0 / 0.3)" stroke-width="1.2" stroke-linecap="round"/>` : ""}</svg>`,
      );
      this.all.set(kind, el.lastElementChild as SVGSVGElement);
    }
    this.all.get("arrow")!.classList.add("on");
  }

  as(kind: Kind) {
    if (kind === this.kind) return;
    this.all.get(this.kind)!.classList.remove("on");
    this.all.get(kind)!.classList.add("on");
    this.kind = kind;
    this.el.dataset.as = kind;
  }

  /** Points it in a direction. */
  turn(to: number) {
    for (const [kind, svg] of this.all) {
      const { points } = SHAPES[kind];
      if (points !== undefined) svg.style.rotate = `${(to - points).toFixed(3)}rad`;
    }
  }
}
