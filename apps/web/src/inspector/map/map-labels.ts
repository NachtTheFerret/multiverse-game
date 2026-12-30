import { MAP, type Spot } from "./map-layout";

/** A text to write beside a point: the point, how far it keeps from it, and its size. */
export type Wanted = Spot & { key: string; text: string; size: number; clear: number };
export type Written = Spot & { anchor: "start" | "middle" | "end" };
export type Box = { left: number; top: number; right: number; bottom: number };

// The mean width of a letter, for the height of the font.
const LETTER = 0.55;

/** The box a mark of that radius takes. */
export function disc(at: Spot, radius: number): Box {
  return { left: at.x - radius, top: at.y - radius, right: at.x + radius, bottom: at.y + radius };
}

// How close together the marks of a line are, and how wide each is.
const STEP = 16;
const THICK = 4;

/** Marks all along a line, for texts to keep off it. */
export function along(line: Spot[]): Box[] {
  return line.slice(1).flatMap((to, rank) => {
    const from = line[rank] ?? to;
    const count = Math.ceil(Math.hypot(to.x - from.x, to.y - from.y) / STEP);
    return Array.from({ length: count }, (_, at) => {
      const part = at / count;
      const spot = { x: from.x + (to.x - from.x) * part, y: from.y + (to.y - from.y) * part };
      return disc(spot, THICK);
    });
  });
}

/** The width a text takes, about. */
export const widthOf = (text: string, size: number) => text.length * size * LETTER;

// Right, left, above, below, then the corners, then the same farther off.
function places(wanted: Wanted, width: number): { box: Box; written: Written }[] {
  const { x, y, size } = wanted;
  return [1, 2, 3].flatMap((step) => {
    const off = wanted.clear * step + 6;
    const at = (left: number, top: number, anchor: Written["anchor"]) => {
      const middle = anchor === "start" ? 0 : anchor === "end" ? width : width / 2;
      return {
        box: { left, top, right: left + width, bottom: top + size },
        written: { x: left + middle, y: top + size * 0.8, anchor },
      };
    };
    return [
      at(x + off, y - size / 2, "start"),
      at(x - off - width, y - size / 2, "end"),
      at(x - width / 2, y - off - size, "middle"),
      at(x - width / 2, y + off, "middle"),
      at(x + off, y - off - size, "start"),
      at(x - off - width, y - off - size, "end"),
      at(x + off, y + off, "start"),
      at(x - off - width, y + off, "end"),
    ];
  });
}

// The surface two boxes share.
function shared(a: Box, b: Box): number {
  const width = Math.min(a.right, b.right) - Math.max(a.left, b.left);
  const height = Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top);
  return Math.max(0, width) * Math.max(0, height);
}

/**
 * Writes each text where it covers no mark and no text written before it, inside the drawing.
 * The first asked is the first served; with no free place, the one that covers least.
 */
export function placeLabels(wanted: Wanted[], marks: Box[]): Map<string, Written> {
  const taken = [...marks];
  const found = new Map<string, Written>();
  const drawing = { left: 0, top: 0, right: MAP.width, bottom: MAP.height };
  for (const one of wanted) {
    const width = widthOf(one.text, one.size);
    const scored = places(one, width).map((place) => {
      const whole = (place.box.right - place.box.left) * one.size;
      const outside = whole - shared(place.box, drawing);
      const covered = taken.reduce((sum, box) => sum + shared(place.box, box), 0);
      return { ...place, cost: covered + outside * 10 };
    });
    const [best] = scored.toSorted((a, b) => a.cost - b.cost);
    if (!best) continue;
    taken.push(best.box);
    found.set(one.key, best.written);
  }
  return found;
}
