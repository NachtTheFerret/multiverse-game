import type {
  EffectView,
  FactView,
  PointView,
  PushView,
  ThresholdView,
} from "#src/generated/protocol";
import { labels } from "../labels";
import { shown } from "../shown";

/** A push as the panel shows it: what pushes, the points, and how they come about. */
export type PushLine = {
  title: string;
  amount: string;
  detail: string;
  sources: string[];
  /** How many sources are left unnamed. */
  others: number;
};

// Past that many, the sources of a crowd are counted rather than named.
const NAMED = 10;

/** A number with its sign, as points pushed or added. */
export function signed(value: string): string {
  const text = shown(value);
  return text === "0" || text.startsWith("−") ? text : `+${text}`;
}

export function pushLine(push: PushView): PushLine {
  const [first] = push.sources;
  const crowd = push.scope === "contacts" || push.scope === "container";
  const title = crowd
    ? labels.crowd[push.scope === "contacts" ? "contacts" : "container"](
        push.what,
        push.sources.length,
      )
    : labels.one(push.what, first?.entity.name ?? labels.nothing);
  const factors = [
    crowd
      ? labels.averageLevel(shown(push.weight))
      : labels.level(first ? shown(first.value) : labels.none, shown(push.weight)),
    labels.strength(shown(push.strength)),
  ];
  if (push.sensitivity) {
    const { factor, name, value } = push.sensitivity;
    factors.push(labels.sensitivity(shown(factor), name, shown(value)));
  }
  if (push.place) {
    const { at, factor, name, value } = push.place;
    factors.push(labels.place(shown(factor), at.name, name, shown(value)));
  }
  const sum = factors.join(" × ");
  // Worn takes points off the push, worse adds some, whichever way it pushes.
  const worn = Number(push.worn);
  const fades = worn * (Number(push.amount) - worn) < 0;
  const habit = (fades ? labels.usedTo : labels.worse)(signed(push.worn));
  return {
    title,
    amount: signed(push.amount),
    // A change too small to be written is not mentioned.
    detail: signed(push.worn) === signed("0") ? sum : `${sum} · ${habit}`,
    sources: crowd
      ? push.sources
          .slice(0, NAMED)
          .map((source) => labels.source(source.entity.name, shown(source.weight)))
      : [],
    others: crowd ? Math.max(0, push.sources.length - NAMED) : 0,
  };
}

/** The pushes of a value: two that would read the same also say which link they are. */
export function pushLines(pushes: PushView[]): PushLine[] {
  const lines = pushes.map(pushLine);
  return lines.map((line, at) => {
    const twin = lines.some((other, place) => place !== at && other.title === line.title);
    const link = pushes[at]?.link ?? "";
    return twin ? { ...line, title: labels.namedLink(line.title, link) } : line;
  });
}

export function effectLine(effect: EffectView): string {
  const does = [
    effect.add === "0" ? null : signed(effect.add),
    effect.percent === "0" ? null : `${signed(effect.percent)} %`,
  ].filter((part) => part !== null);
  const from = [
    ...effect.profiles.map((profile) => labels.fromProfile(profile)),
    ...(effect.own ? [labels.putOn] : []),
    ...effect.places.map((place) => labels.fromPlace(place)),
  ];
  const why =
    effect.cut_by.length > 0
      ? labels.cutBy(effect.cut_by)
      : effect.status !== "counted" && labels.effectStatus[effect.status];
  const status = why ? ` · ${why}` : "";
  const what = does.length > 0 ? ` : ${does.join(labels.and)}` : "";
  return `${effect.name}${what} (${from.join(", ")})${status}`;
}

export function bound(threshold: ThresholdView): string {
  const property = threshold.property.toLocaleLowerCase();
  const value = shown(threshold.value);
  return labels.bound(property, value, threshold.at_least, threshold.risk);
}

export function factText(fact: FactView): string {
  const against = fact.against ? [labels.against(fact.against.name)] : [];
  const count = fact.members === null ? [] : [labels.acts(fact.members)];
  return [fact.actor.name, ...count, ...against, ...fact.because.map(bound)].join(", ");
}

/** A day and its value, as a number to be drawn. */
export type Point = { day: number; value: number };

/** The line of a curve: a value stays as it was until the day it changes, then up to today. */
export function curve(history: PointView[], today: number): Point[] {
  const points: Point[] = [];
  for (const each of history) {
    const last = points.at(-1);
    if (last && each.day - 1 > last.day) points.push({ day: each.day - 1, value: last.value });
    points.push({ day: each.day, value: Number(each.value) });
  }
  const last = points.at(-1);
  if (last && today > last.day) points.push({ day: today, value: last.value });
  return points;
}

/** The value a curve shows on a day it has a point or a line for. */
export function valueOn(points: Point[], day: number): number {
  return points.findLast((point) => point.day <= day)?.value ?? 0;
}

/** The days written under a curve: every fifth, or wider apart over a long one. */
export function days(first: number, last: number): number[] {
  const apart = Math.max(5, Math.ceil((last - first) / 40) * 5);
  const written = [first];
  for (let day = Math.ceil(first / apart) * apart; day < last; day += apart) {
    // Too near an end, the two would be written over each other. The last one ends on its day
    // rather than standing over it, so it needs more room.
    if (day - first >= apart / 2 && last - day >= apart * 0.75) written.push(day);
  }
  return last > first ? [...written, last] : written;
}

/**
 * Which names have room to be written, each ending where its mark stands: the latest first, then
 * each one that stays clear of the one written after it. The marks may come in any order.
 */
export function roomy(ends: number[], widths: number[]): boolean[] {
  const written = ends.map(() => false);
  let taken = Infinity;
  const latestFirst = [...ends.entries()].toSorted(([, one], [, other]) => other - one);
  for (const [at, end] of latestFirst) {
    const start = end - (widths[at] ?? 0);
    if (start < 0 || end > taken) continue;
    written[at] = true;
    taken = start;
  }
  return written;
}

/**
 * The values written beside a curve: from zero, four steps to the farther end of the curve, and
 * as many on the other side as it needs.
 */
export function steps(low: number, high: number): number[] {
  const apart = Math.max(high, -low) / 4;
  const written = [];
  for (let at = -Math.floor(-low / apart) * apart; at <= high; at += apart) written.push(at);
  return written;
}

/** Where the name of a level is written: at which end of the curve, and on which side of its line. */
export type Spot = { right: boolean; above: boolean };

// The share of a curve a name covers, along it and up from its line.
const WIDE = 0.4;
const TALL = 0.09;
const SAMPLES = 80;

/** The spot the curve runs through the least; on a tie, the left end and the preferred side. */
export function spot(points: Point[], level: number, range: number, sides: boolean[]): Spot {
  const first = points[0]?.day ?? 0;
  const length = (points.at(-1)?.day ?? first) - first;
  // How often the curve is inside the box the name would fill.
  const crossed = ({ right, above }: Spot) => {
    let inside = 0;
    for (let sample = 0; sample <= SAMPLES; sample++) {
      const along = (WIDE * sample) / SAMPLES;
      const at = between(points, first + length * (right ? 1 - along : along));
      const up = ((at - level) / range) * (above ? 1 : -1);
      if (up >= 0 && up <= TALL) inside++;
    }
    return inside;
  };
  return [false, true]
    .flatMap((right) => sides.map((above) => ({ right, above })))
    .reduce((best, each) => (crossed(each) < crossed(best) ? each : best));
}

/** The height of the line drawn at any moment, between two points too. */
function between(points: Point[], day: number): number {
  const next = points.findIndex((point) => point.day >= day);
  const to = points[next];
  const from = points[next - 1];
  if (!to || !from) return to?.value ?? points.at(-1)?.value ?? 0;
  return from.value + ((to.value - from.value) * (day - from.day)) / (to.day - from.day);
}

/** The sum that gives the target, saying so when the limits brought it back. */
export function targetSum(rest: string, total: string, target: string): string {
  const pushed = shown(total);
  const down = pushed.startsWith("−");
  const sum = labels.sum(shown(rest), down ? "−" : "+", down ? pushed.slice(1) : pushed);
  const raw = Number(rest) + Number(total);
  if (Math.abs(raw - Number(target)) < 0.001) return `${sum} = ${shown(target)}`;
  return `${sum} = ${shown(raw)}, ${labels.broughtBack(shown(target))}`;
}

/** How the effects that count change a number, written as a sum. */
export function effectSum(effects: EffectView[], moment: string, value: string): string | null {
  const counted = effects.filter((effect) => effect.status === "counted");
  const add = counted.reduce((total, effect) => total + Number(effect.add), 0);
  const percent = counted.reduce((total, effect) => total + Number(effect.percent), 0);
  if (add === 0 && percent === 0) return null;
  const base =
    add === 0 ? shown(moment) : `(${shown(moment)} ${add < 0 ? "−" : "+"} ${shown(Math.abs(add))})`;
  const share = percent === 0 ? "" : ` × ${shown(100 + percent)} %`;
  const raw = (Number(moment) + add) * (1 + percent / 100);
  if (Math.abs(raw - Number(value)) < 0.01) return `${base}${share} = ${shown(value)}`;
  return `${base}${share} = ${shown(raw)}, ${labels.broughtBack(shown(value))}`;
}
