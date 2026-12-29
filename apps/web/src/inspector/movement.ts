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
export type PushLine = { title: string; amount: string; detail: string; sources: string[] };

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
      ? push.sources.map((source) => labels.source(source.entity.name, shown(source.weight)))
      : [],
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
