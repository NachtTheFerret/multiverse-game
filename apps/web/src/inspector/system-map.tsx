import type { KeyboardEvent } from "react";

import type { MapView } from "#src/generated/protocol";
import { labels } from "#src/labels";

import { MAP, placeBodies, placeTrips, type PlacedTrip } from "./map-layout";
import { TripPanel } from "./trip-panel";

// The angle of the way of a trip on the drawing, in degrees.
function heading({ start_at, end_at }: PlacedTrip): number {
  return (Math.atan2(end_at.y - start_at.y, end_at.x - start_at.x) * 180) / Math.PI;
}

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
              <line
                className="way"
                x1={trip.start_at.x}
                y1={trip.start_at.y}
                x2={trip.end_at.x}
                y2={trip.end_at.y}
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
          {bodies.map((body) => (
            <g
              key={body.id}
              className={`body depth-${Math.min(body.depth, 2)}${body.holds ? " holds" : ""}`}
              {...opens(body.id, body.name)}
            >
              <circle cx={body.x} cy={body.y} r={[22, 12, 6][Math.min(body.depth, 2)]} />
              <text x={body.x + 24} y={body.y - 8}>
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
          {trips.map((trip) => (
            <g
              key={trip.traveller.id}
              className="traveller"
              {...opens(trip.traveller.id, trip.traveller.name)}
            >
              {/* An arrow head turned towards where it goes. */}
              <path
                d="M 14 0 L -10 -9 L -10 9 Z"
                transform={`translate(${trip.at.x} ${trip.at.y}) rotate(${heading(trip)})`}
              />
              <text x={trip.at.x + 14} y={trip.at.y + 24}>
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
