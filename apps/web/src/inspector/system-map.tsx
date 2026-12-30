import type { KeyboardEvent } from "react";

import type { MapView } from "#src/generated/protocol";
import { labels } from "#src/labels";

import { MAP, placeBodies, placeTrips, placeZones } from "./map-layout";
import { TripPanel } from "./trip-panel";

type Props = {
  map: MapView;
  onEntity: (id: string) => void;
  onSystem: (system: number) => void;
};

/** One system seen from above: what turns around what, and who is on the way. */
export function SystemMap({ map, onEntity, onSystem }: Props) {
  const bodies = placeBodies(map.bodies);
  const trips = placeTrips(map, bodies);
  const centres = new Map(bodies.map((body) => [body.id, body]));
  const zones = placeZones(map.zones, bodies);
  // A point of the map reads as a button that opens its sheet.
  const opens = (id: string, name: string) => ({
    role: "button",
    tabIndex: 0,
    "aria-label": name,
    onClick: () => onEntity(id),
    onKeyDown: (event: KeyboardEvent) => {
      if (event.key !== "Enter" && event.key !== " ") return;
      // The space bar would scroll the page too.
      event.preventDefault();
      onEntity(id);
    },
  });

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
            <g key={`${zone.around} ${rank}`} className="zone">
              <circle cx={zone.x} cy={zone.y} r={zone.outer} />
              {zone.inner > 0 && (
                <circle className="inside" cx={zone.x} cy={zone.y} r={zone.inner} />
              )}
              <text textAnchor="middle" x={zone.x} y={zone.y + zone.outer + 24}>
                {labels.zone(zone.danger, zone.pace)}
              </text>
            </g>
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
          {trips.map((trip) => (
            <g key={trip.traveller.id}>
              <polyline
                className="way"
                points={trip.line.map(({ x, y }) => `${x},${y}`).join(" ")}
              />
              <circle className="ghost" cx={trip.end_at.x} cy={trip.end_at.y} r={10} />
              <text
                className="arrival"
                textAnchor="middle"
                x={trip.end_at.x}
                y={trip.end_at.y + 34}
              >
                {labels.atArrival(trip.to.name)}
              </text>
            </g>
          ))}
          {/* Moons first: a planet and its name stay on top of what turns round it. */}
          {bodies
            .toSorted((a, b) => b.depth - a.depth)
            .map((body) => (
              <g
                key={body.id}
                className={`body depth-${Math.min(body.depth, 2)}${body.holds ? " holds" : ""}`}
                {...opens(body.id, body.name)}
              >
                <circle cx={body.x} cy={body.y} r={[22, 12, 6][Math.min(body.depth, 2)]} />
                {/* A moon is named below, clear of the name of its planet. */}
                <text x={body.x + 24} y={body.y + (body.depth > 1 ? 18 : -8)}>
                  {body.name}
                </text>
              </g>
            ))}
          {/* Above the bodies: what one leaves from would hide it. */}
          {trips.map((trip) => (
            <circle
              key={trip.traveller.id}
              className="start"
              cx={trip.start_at.x}
              cy={trip.start_at.y}
              r={6}
            />
          ))}
          {map.ships.map(({ ship, at }, rank) => {
            const body = centres.get(at);
            // Those of one body are listed one under the other.
            const below = map.ships.slice(0, rank).filter((other) => other.at === at).length;
            return (
              body && (
                <g key={ship.id} className="ship" {...opens(ship.id, ship.name)}>
                  <path d={`M ${body.x - 28} ${body.y + 14 + below * 26} l 9 9 -9 9 -9 -9 z`} />
                  <text textAnchor="end" x={body.x - 44} y={body.y + 30 + below * 26}>
                    {labels.atRest(ship.name)}
                  </text>
                </g>
              )
            );
          })}
          {trips.map((trip) => (
            <g
              key={trip.traveller.id}
              className="traveller"
              {...opens(trip.traveller.id, trip.traveller.name)}
            >
              {/* An arrow head turned towards where it goes. */}
              <path
                d="M 14 0 L -10 -9 L -10 9 Z"
                transform={`translate(${trip.at.x} ${trip.at.y}) rotate(${trip.heading})`}
              />
              <text textAnchor="end" x={trip.at.x - 14} y={trip.at.y - 10}>
                {labels.underWay(trip.traveller.name, trip.percent)}
              </text>
            </g>
          ))}
        </svg>
      </main>
      <TripPanel trips={map.trips} onEntity={onEntity} />
    </div>
  );
}
