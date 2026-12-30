import { around, type PlacedZone } from "./map-layout";

// How many rocks are drawn in a field, and how large.
const ROCKS = 12;
const SIZES = [3, 2, 3.5, 2.5];

// A full turn, as a path of two halves.
const turn = ({ x, y }: PlacedZone, r: number) =>
  `M ${x - r} ${y} a ${r} ${r} 0 1 0 ${2 * r} 0 a ${r} ${r} 0 1 0 ${-2 * r} 0 Z`;

/** A zone drawn: a disc, or a ring with its hole left open, and rocks when it is a field. */
export function ZoneMark({ zone }: { zone: PlacedZone }) {
  const ring = zone.inner > 0;
  const middle = ring ? (zone.inner + zone.outer) / 2 : zone.outer * 0.7;
  return (
    <g className="zone">
      <path fillRule="evenodd" d={turn(zone, zone.outer) + (ring ? turn(zone, zone.inner) : "")} />
      {zone.rock &&
        Array.from({ length: ROCKS }, (_, rank) => {
          const at = around(zone, middle + ((rank % 3) - 1) * 5, (rank * 1000) / ROCKS + 20);
          return <circle key={rank} className="rock" cx={at.x} cy={at.y} r={SIZES[rank % 4]} />;
        })}
    </g>
  );
}
