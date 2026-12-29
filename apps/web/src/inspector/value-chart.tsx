import type { FactView, ValueView } from "#src/generated/protocol";
import { labels } from "#src/labels";
import { shown } from "#src/shown";

import { curve } from "./movement";

type Props = { value: ValueView; entity: string; facts: FactView[]; today: number };

const WIDTH = 600;
const HEIGHT = 220;
const LEFT = 36;
const RIGHT = 8;
const TOP = 20;
const BOTTOM = 22;

/** A value day after day, with where it is heading, the bounds watched and what they set off. */
export function ValueChart({ value, entity, facts, today }: Props) {
  const { history, thresholds, target, pushes } = value.movement;
  const points = curve(history, today);
  const first = points[0]?.day ?? today;
  const levels = thresholds.map((threshold) => Number(threshold.value));
  const all = [...points.map((point) => point.value), ...levels, Number(target)];
  const low = Math.min(0, ...all);
  const high = value.is_bar ? 100 : Math.max(10, ...all);

  const x = (day: number) =>
    LEFT + ((day - first) / Math.max(1, today - first)) * (WIDTH - LEFT - RIGHT);
  const y = (at: number) => TOP + ((high - at) / (high - low)) * (HEIGHT - TOP - BOTTOM);
  const line = (at: number, className: string, text: string, above: boolean) => (
    <g key={`${className} ${text}`} className={className}>
      <line x1={LEFT} x2={WIDTH - RIGHT} y1={y(at)} y2={y(at)} />
      <text x={LEFT + 4} y={y(at) + (above ? -4 : 12)}>
        {text}
      </text>
    </g>
  );
  // Those of this entity that a bound on this value set off.
  const own = facts.filter(
    (fact) =>
      fact.actor.id === entity &&
      fact.day >= first &&
      fact.because.some((threshold) => threshold.property === value.name),
  );

  return (
    <figure>
      <h2>{labels.curve(value.name, today - first + 1)}</h2>
      <svg
        viewBox={`0 0 ${WIDTH} ${HEIGHT}`}
        role="img"
        aria-label={labels.curve(value.name, today - first + 1)}
      >
        {[...new Set([low, 0, high / 2, high])].map((at) => (
          <g key={at} className="grid">
            <line x1={LEFT} x2={WIDTH - RIGHT} y1={y(at)} y2={y(at)} />
            <text x={LEFT - 6} y={y(at) + 4} textAnchor="end">
              {shown(at)}
            </text>
          </g>
        ))}
        <text x={LEFT} y={HEIGHT - 6}>
          {labels.shortDay(first)}
        </text>
        <text x={WIDTH - RIGHT} y={HEIGHT - 6} textAnchor="end">
          {labels.shortDay(today)}
        </text>
        {pushes.length > 0 &&
          line(Number(target), "target", labels.target(shown(target)), Number(target) < high * 0.9)}
        {thresholds.map((threshold) =>
          line(
            Number(threshold.value),
            "bound",
            labels.boundOf(threshold.act, shown(threshold.value)),
            false,
          ),
        )}
        {own.map((fact) => (
          <g key={`${fact.day} ${fact.act}`} className="fact">
            <line x1={x(fact.day)} x2={x(fact.day)} y1={TOP} y2={HEIGHT - BOTTOM} />
            <text x={x(fact.day)} y={TOP - 6} textAnchor="end">
              {labels.mark(fact.act, fact.day)}
            </text>
          </g>
        ))}
        <polyline points={points.map((point) => `${x(point.day)},${y(point.value)}`).join(" ")} />
      </svg>
    </figure>
  );
}
