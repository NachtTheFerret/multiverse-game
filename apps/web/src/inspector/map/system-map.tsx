import { type KeyboardEvent, useState } from "react";

import type { MapView } from "#src/generated/protocol";
import { labels } from "#src/labels";

import { along, disc, placeLabels, type Wanted, widthOf } from "./map-labels";
import { MAP, placeBodies, placeTrips, placeZones, type Spot, splitAt } from "./map-layout";
import { MapPanel, type Quay } from "./map-panel";
import { ZoneMark } from "./zone-mark";

type Props = {
  map: MapView;
  onEntity: (id: string) => void;
  onSystem: (system: number) => void;
};

const RADIUS = [22, 12, 6];
const MARKER = 14;
const radius = (depth: number) => RADIUS[Math.min(depth, 2)] ?? MARKER;
const points = (line: Spot[]) => line.map(({ x, y }) => `${x},${y}`).join(" ");

// A mark of the map reads as a button.
const acts = (act: () => void, name: string) => ({
  role: "button",
  tabIndex: 0,
  "aria-label": name,
  onClick: act,
  onKeyDown: (event: KeyboardEvent) => {
    if (event.key !== "Enter" && event.key !== " ") return;
    // The space bar would scroll the page too.
    event.preventDefault();
    act();
  },
});
/** One system seen from above: what turns around what, and who is on the way. */
export function SystemMap({ map, onEntity, onSystem }: Props) {
  const [chosen, setChosen] = useState<string | null>(null);
  const [openQuay, setOpenQuay] = useState<string | null>(null);
  const bodies = placeBodies(map.bodies);
  const trips = placeTrips(map, bodies);
  const centres = new Map(bodies.map((body) => [body.id, body]));
  const zones = placeZones(map.zones, bodies);
  const quays: (Quay & Spot)[] = bodies.flatMap((body) => {
    const ships = map.ships.filter(({ at }) => at === body.id).map(({ ship }) => ship);
    const spot = { x: body.x, y: body.y };
    return ships.length > 0 ? [{ id: body.id, name: body.name, ships, ...spot }] : [];
  });
  // Who is chosen may have arrived since.
  const highlighted = trips.some((trip) => trip.traveller.id === chosen) ? chosen : null;
  const dimmed = (id: string) => (highlighted !== null && highlighted !== id ? " dimmed" : "");

  // The travellers are written first, then the bodies, then what is around them.
  const wanted: Wanted[] = [
    ...trips.map((trip) => ({
      key: trip.traveller.id,
      text: labels.underWay(trip.traveller.name, trip.percent),
      size: 18,
      clear: MARKER,
      ...trip.at,
    })),
    ...bodies.map((body) => ({
      key: body.id,
      text: body.name,
      size: 20,
      clear: radius(body.depth),
      x: body.x,
      y: body.y,
    })),
    ...quays.map((quay) => ({
      key: `quay ${quay.id}`,
      // With the room its pill takes around it.
      text: `  ${labels.atQuay(quay.ships.length)}  `,
      size: 18,
      clear: MARKER,
      x: quay.x,
      y: quay.y,
    })),
    ...zones.map((zone, rank) => ({
      key: `zone ${rank}`,
      text: labels.zone(zone.danger, zone.pace, zone.rock, zone.inner > 0),
      size: 17,
      clear: zone.outer,
      x: zone.x,
      y: zone.y,
    })),
  ];
  const written = placeLabels(wanted, [
    ...trips.map((trip) => disc(trip.at, MARKER)),
    ...trips.flatMap((trip) => along(trip.line)),
    ...bodies.map((body) => disc(body, radius(body.depth))),
  ]);
  const text = (key: string, content: string, className?: string) => {
    const at = written.get(key);
    return (
      at && (
        <text className={className} textAnchor={at.anchor} x={at.x} y={at.y}>
          {content}
        </text>
      )
    );
  };
  const opens = (id: string, name: string) => acts(() => onEntity(id), name);
  const shows = (id: string) => () => setOpenQuay(openQuay === id ? null : id);

  return (
    <div className="map">
      <main>
        {map.systems.length > 1 && (
          <div className="systems" role="group" aria-label={labels.systems}>
            {map.systems.map((system) => (
              <button
                type="button"
                key={system}
                aria-pressed={system === map.system}
                onClick={() => onSystem(system)}
              >
                {labels.system(system)}
              </button>
            ))}
          </div>
        )}
        <svg viewBox={`0 0 ${MAP.width} ${MAP.height}`} aria-label={labels.map}>
          {zones.map((zone, rank) => (
            <ZoneMark key={`${zone.around} ${rank}`} zone={zone} />
          ))}
          {bodies.map((body) => {
            const centre = body.around === null ? undefined : centres.get(body.around);
            return (
              centre && (
                <circle
                  key={body.id}
                  className="orbit"
                  cx={centre.x}
                  cy={centre.y}
                  r={body.circle}
                />
              )
            );
          })}
          {trips.map((trip, rank) => {
            const [done, left] = splitAt(trip.line, trip.at);
            return (
              <g key={trip.traveller.id} className={`tone-${rank % 6}${dimmed(trip.traveller.id)}`}>
                <polyline className="done" points={points(done)} />
                <polyline className="way" points={points(left)} />
                <circle className="ghost" cx={trip.end_at.x} cy={trip.end_at.y} r={10} />
              </g>
            );
          })}
          {/* Moons first: a planet stays on top of what turns round it. */}
          {bodies
            .toSorted((a, b) => b.depth - a.depth)
            .map((body) => (
              <g
                key={body.id}
                className={`body depth-${Math.min(body.depth, 2)}${body.holds ? " holds" : ""}`}
                {...opens(body.id, body.name)}
              >
                <circle cx={body.x} cy={body.y} r={radius(body.depth)} />
                {text(body.id, body.name)}
              </g>
            ))}
          {zones.map((zone, rank) => (
            <g key={`${zone.around} ${rank}`} className="zone">
              {text(`zone ${rank}`, labels.zone(zone.danger, zone.pace, zone.rock, zone.inner > 0))}
            </g>
          ))}
          {quays.map((quay) => {
            const at = written.get(`quay ${quay.id}`);
            const label = labels.atQuay(quay.ships.length);
            return (
              at && (
                <g
                  key={quay.id}
                  className="quay"
                  {...acts(shows(quay.id), `${label}, ${quay.name}`)}
                >
                  <rect
                    x={
                      at.x -
                      (at.anchor === "end" ? 1 : at.anchor === "middle" ? 0.5 : 0) *
                        widthOf(label, 18) -
                      8
                    }
                    y={at.y - 19}
                    width={widthOf(label, 18) + 16}
                    height={26}
                    rx={13}
                  />
                  {text(`quay ${quay.id}`, label)}
                </g>
              )
            );
          })}
          {trips.map((trip, rank) => (
            <g
              key={trip.traveller.id}
              className={`traveller tone-${rank % 6}${dimmed(trip.traveller.id)}`}
              {...opens(trip.traveller.id, trip.traveller.name)}
            >
              <circle cx={trip.at.x} cy={trip.at.y} r={MARKER} />
              <text className="number" textAnchor="middle" x={trip.at.x} y={trip.at.y + 6}>
                {rank + 1}
              </text>
              {text(trip.traveller.id, labels.underWay(trip.traveller.name, trip.percent), "name")}
            </g>
          ))}
        </svg>
      </main>
      <MapPanel
        trips={map.trips}
        quays={quays}
        chosen={highlighted}
        openQuay={openQuay}
        onChoose={(id) => setChosen(chosen === id ? null : id)}
        onQuay={(id) => shows(id)()}
        onEntity={onEntity}
      />
    </div>
  );
}
