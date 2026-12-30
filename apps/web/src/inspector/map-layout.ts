import type { BodyView, MapPoint, MapView, TripView } from "#src/generated/protocol";

/** The size of the drawing, in its own units. */
export const MAP = { width: 1400, height: 900 };

// The widest circle round a centre, and round what turns around something itself.
const REACH = 400;
const NEAR = 40;

export type Spot = { x: number; y: number };
export type PlacedBody = BodyView & Spot & { depth: number; circle: number };
export type PlacedTrip = TripView & { start_at: Spot; end_at: Spot; at: Spot };

/** A point so many thousandths of a turn round a centre. The angle zero is to the right. */
export function around(centre: Spot, radius: number, turn: number): Spot {
  const angle = (turn / 1000) * 2 * Math.PI;
  return { x: centre.x + radius * Math.cos(angle), y: centre.y - radius * Math.sin(angle) };
}

/**
 * Places the bodies, not to scale: circles round a centre are spread evenly, the nearest first,
 * so that a moon shows beside its planet. What turns around nothing and holds nothing is lined
 * up at the bottom.
 */
export function placeBodies(bodies: BodyView[]): PlacedBody[] {
  const held = (id: string) =>
    bodies.filter((body) => body.around === id).toSorted((a, b) => a.radius_km - b.radius_km);
  const roots = bodies.filter((body) => body.around === null);
  const centres = roots.filter((root) => held(root.id).length > 0);
  const loose = roots.filter((root) => held(root.id).length === 0);
  const placed: PlacedBody[] = [];

  const place = (body: BodyView, spot: Spot, depth: number, circle: number, reach: number) => {
    placed.push({ ...body, ...spot, depth, circle });
    const inner = held(body.id);
    inner.forEach((child, rank) => {
      const radius = depth === 0 ? (reach * (rank + 1)) / inner.length : NEAR * (1 + rank * 0.6);
      place(child, around(spot, radius, child.turn), depth + 1, radius, reach);
    });
  };

  const width = MAP.width / Math.max(centres.length, 1);
  centres.forEach((centre, at) => {
    const middle = { x: width * (at + 0.5), y: MAP.height / 2 };
    place(centre, middle, 0, 0, Math.min(REACH, width / 2 - NEAR));
  });
  loose.forEach((body, at) => {
    const spot = { x: (MAP.width * (at + 1)) / (loose.length + 1), y: MAP.height - NEAR };
    place(body, spot, 1, 0, 0);
  });
  return placed;
}

/** Each trip as a straight line, the traveller as far along it as its time has gone. */
export function placeTrips(map: MapView, bodies: PlacedBody[]): PlacedTrip[] {
  const byId = new Map(bodies.map((body) => [body.id, body]));
  // A body as it stands at the date of the point: on its circle round where its centre is now.
  const spot = (point: MapPoint): Spot => {
    const body = point.body === null ? undefined : byId.get(point.body);
    if (!body) return { x: NEAR, y: NEAR };
    const centre = body.around === null ? undefined : byId.get(body.around);
    return centre ? around(centre, body.circle, point.turn) : body;
  };
  return map.trips.map((trip) => {
    const start_at = spot(trip.start);
    const end_at = spot(trip.end);
    const done = trip.percent / 100;
    const at = {
      x: start_at.x + (end_at.x - start_at.x) * done,
      y: start_at.y + (end_at.y - start_at.y) * done,
    };
    return { ...trip, start_at, end_at, at };
  });
}
