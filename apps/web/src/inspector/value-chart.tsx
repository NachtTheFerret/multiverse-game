import type { FactView, ValueView } from "#src/generated/protocol";
import { labels } from "#src/labels";
import { shown } from "#src/shown";

import { curve, days, roomy, spot, steps, valueOn } from "./movement";

type Props = { value: ValueView; marks: FactView[]; today: number };

const WIDTH = 600;
const HEIGHT = 220;
const LEFT = 36;
const RIGHT = 8;
const TOP = 20;
const BOTTOM = 22;
// The room a letter of a mark takes, and the gap kept after its name.
const LETTER = 6;
const GAP = 6;

/** A value day after day, with where it is heading, the bounds watched and what they set off. */
export function ValueChart({ value, marks, today }: Props) {
  const { history, thresholds, target, pushes } = value.movement;
  const points = curve(history, today);
  const first = points[0]?.day ?? today;
  const levels = thresholds.map((threshold) => Number(threshold.value));
  const all = [...points.map((point) => point.value), ...levels, Number(target)];
  const low = Math.min(0, ...all);
  const high = value.is_bar ? Number(value.bar_bounds[1]) : Math.max(10, ...all);

  const x = (day: number) =>
    LEFT + ((day - first) / Math.max(1, today - first)) * (WIDTH - LEFT - RIGHT);
  const y = (at: number) => TOP + ((high - at) / (high - low)) * (HEIGHT - TOP - BOTTOM);
  const line = (at: number, className: string) => (
    <line className={className} x1={LEFT} x2={WIDTH - RIGHT} y1={y(at)} y2={y(at)} />
  );
  // Written where the curve runs through them the least.
  const named = (at: number, className: string, text: string, sides: boolean[]) => {
    const { right, above } = spot(points, at, high - low, sides);
    return (
      <text
        key={`${className} ${text}`}
        className={className}
        x={right ? WIDTH - RIGHT - 4 : LEFT + 4}
        y={y(at) + (above ? -4 : 12)}
        textAnchor={right ? "end" : "start"}
      >
        {text}
      </text>
    );
  };
  // Those that a bound on this value set off.
  const set = marks.filter(
    (fact) => fact.day >= first && fact.because.some(({ property }) => property === value.name),
  );
  const markName = (fact: FactView) => labels.mark(value.name.toLocaleLowerCase(), fact.day);
  const widths = set.map((fact) => markName(fact).length * LETTER + GAP);
  // A name ends at its mark, or further right when it would leave the picture.
  const ends = set.map((fact, at) => Math.max(x(fact.day), widths[at] ?? 0));
  const written = roomy(ends, widths);

  return (
    <figure>
      <h2>{labels.curve(value.name, today - first + 1)}</h2>
      <svg
        viewBox={`0 0 ${WIDTH} ${HEIGHT}`}
        role="img"
        aria-label={labels.curve(value.name, today - first + 1)}
      >
        {steps(low, high).map((at) => (
          <g key={at} className="grid">
            <line x1={LEFT} x2={WIDTH - RIGHT} y1={y(at)} y2={y(at)} />
            <text x={LEFT - 6} y={y(at) + 4} textAnchor="end">
              {shown(at)}
            </text>
          </g>
        ))}
        {days(first, today).map((day) => (
          <text key={day} x={x(day)} y={HEIGHT - 6} textAnchor={day === today ? "end" : "middle"}>
            {labels.shortDay(day)}
          </text>
        ))}
        {pushes.length > 0 && line(Number(target), "target")}
        {thresholds.map((threshold) => (
          <g key={`${threshold.act} ${threshold.value}`}>
            {line(Number(threshold.value), "bound")}
          </g>
        ))}
        {set.map((fact, at) => (
          <g key={`${fact.day} ${fact.act}`} className="fact">
            <line x1={x(fact.day)} x2={x(fact.day)} y1={TOP} y2={HEIGHT - BOTTOM} />
            {written[at] && (
              <text x={ends[at]} y={TOP - 6} textAnchor="end">
                {markName(fact)}
              </text>
            )}
          </g>
        ))}
        <polyline points={points.map((point) => `${x(point.day)},${y(point.value)}`).join(" ")} />
        {set.map((fact) => (
          <circle
            key={`${fact.day} ${fact.act}`}
            cx={x(fact.day)}
            cy={y(valueOn(points, fact.day))}
            r="4"
          />
        ))}
        {pushes.length > 0 &&
          named(
            Number(target),
            "target",
            labels.target(shown(target)),
            // Over a target near the top there is no room.
            Number(target) < high * 0.9 ? [true, false] : [false],
          )}
        {thresholds.map((threshold) =>
          named(
            Number(threshold.value),
            "bound",
            labels.boundOf(threshold.act, shown(threshold.value), threshold.risk),
            [false, true],
          ),
        )}
      </svg>
    </figure>
  );
}
