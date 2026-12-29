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
  return {
    title,
    amount: signed(push.amount),
    detail: factors.join(" × "),
    sources: crowd
      ? push.sources
          .slice(0, NAMED)
          .map((source) => labels.source(source.entity.name, shown(source.weight)))
      : [],
    others: crowd ? Math.max(0, push.sources.length - NAMED) : 0,
  };
}

export function effectLine(effect: EffectView): string {
  const does = [
    effect.add === "0" ? null : signed(effect.add),
    effect.percent === "0" ? null : `${signed(effect.percent)} %`,
  ].filter((part) => part !== null);
  const from = [
    ...effect.profiles.map((profile) => labels.fromProfile(profile)),
    ...(effect.own ? [labels.putOn] : []),
  ];
  const status = effect.status === "counted" ? "" : ` · ${labels.effectStatus[effect.status]}`;
  const what = does.length > 0 ? ` : ${does.join(labels.and)}` : "";
  return `${effect.name}${what} (${from.join(", ")})${status}`;
}

export function bound(threshold: ThresholdView): string {
  const property = threshold.property.toLocaleLowerCase();
  return labels.bound(property, shown(threshold.value), threshold.at_least);
}

export function factText(fact: FactView): string {
  return [fact.actor.name, ...fact.because.map(bound)].join(", ");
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
  for (let day = Math.ceil((first + 2) / apart) * apart; day < last - 1; day += apart) {
    written.push(day);
  }
  return last > first ? [...written, last] : written;
}

/** The values written beside a curve: four steps up from zero, and as many below as needed. */
export function steps(low: number, high: number): number[] {
  const apart = high / 4;
  const written = [];
  for (let at = -Math.floor(-low / apart) * apart; at <= high; at += apart) written.push(at);
  return written;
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
