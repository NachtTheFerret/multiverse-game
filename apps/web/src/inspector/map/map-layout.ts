import type {
  BodyView,
  MapPoint,
  MapView,
  PathPoint,
  TripView,
  ZoneView,
} from "#src/generated/protocol";

/** The size of the drawing, in its own units. */
export const MAP = { width: 1400, height: 900 };

// The widest circle round a centre, and round what turns around something itself.
const REACH = 400;
const NEAR = 40;
// A zone round a body nothing turns around, and the thinnest and widest hole of a ring.
const LONE = 68;
const HOLE = { least: 0.45, most: 0.8 };

export type Spot = { x: number; y: number };
export type PlacedBody = BodyView & Spot & { depth: number; circle: number };
export type PlacedTrip = TripView & {
  start_at: Spot;
  end_at: Spot;
  at: Spot;
  /** The points it is drawn through, its ends included. */
  line: Spot[];
};
export type PlacedZone = ZoneView & Spot & { inner: number; outer: number };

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

/**
 * How far a distance from a body is drawn: in step with the circles of what turns around it,
 * which are spread evenly. Without any, it is as far as a first circle.
 */
function scale(centre: string, km: number, bodies: PlacedBody[]): number {
  const marks = [
    { km: 0, at: 0 },
    ...bodies
      .filter((body) => body.around === centre && body.radius_km > 0)
      .map((body) => ({ km: body.radius_km, at: body.circle }))
      .toSorted((a, b) => a.km - b.km),
  ];
  const last = marks.at(-1);
  if (!last || last.km === 0) return km === 0 ? 0 : NEAR;
  const next = marks.findIndex((mark) => mark.km >= km);
  // Past the farthest circle, at the pace of the whole.
  if (next < 0) return (km / last.km) * last.at;
  const [a, b] = [marks[next - 1], marks[next]];
  if (!a || !b) return 0;
  return a.at + ((km - a.km) / (b.km - a.km || 1)) * (b.at - a.at);
}

/**
 * The zones round their bodies, at the scale of the circles. A ring keeps a hole that can be
 * seen. Round a body with nothing to scale it by, a zone takes a size of its own.
 */
export function placeZones(zones: ZoneView[], bodies: PlacedBody[]): PlacedZone[] {
  return zones.flatMap((zone) => {
    const centre = bodies.find((body) => body.id === zone.around);
    if (!centre) return [];
    const lone = !bodies.some((body) => body.around === centre.id && body.radius_km > 0);
    // Those of one lone body keep their sizes to each other, the widest at the size of its own.
    const widest = Math.max(
      ...zones.filter((other) => other.around === centre.id).map((other) => other.outer_km),
    );
    const outer = lone
      ? LONE * Math.max(HOLE.least, zone.outer_km / widest || 0)
      : scale(centre.id, zone.outer_km, bodies);
    const part = Math.max(HOLE.least, Math.min(HOLE.most, zone.inner_km / zone.outer_km || 0));
    const inner =
      zone.inner_km === 0 ? 0 : lone ? outer * part : scale(centre.id, zone.inner_km, bodies);
    return [{ ...zone, x: centre.x, y: centre.y, inner, outer }];
  });
}

/** A way cut where the traveller is: what is done, and what is left. */
export function splitAt(line: Spot[], at: Spot): [Spot[], Spot[]] {
  const piece = nearest(line, at);
  return [
    [...line.slice(0, piece + 1), at],
    [at, ...line.slice(piece + 1)],
  ];
}

/**
 * Each trip along its way: a straight line, or through the points it curves by. The traveller
 * is as far as its time has gone, or where the world says it is on a curved way.
 */
export function placeTrips(map: MapView, bodies: PlacedBody[]): PlacedTrip[] {
  const byId = new Map(bodies.map((body) => [body.id, body]));
  // A body as it stands at the date of the point: on its circle round where its centre is now.
  const spot = (point: MapPoint): Spot => {
    const body = point.body === null ? undefined : byId.get(point.body);
    if (!body) return { x: NEAR, y: NEAR };
    const centre = body.around === null ? undefined : byId.get(body.around);
    return centre ? around(centre, body.circle, point.turn) : body;
  };
  const told = (point: PathPoint): Spot => {
    const centre = byId.get(point.around) ?? { x: NEAR, y: NEAR };
    return around(centre, scale(point.around, point.radius_km, bodies), point.turn);
  };
  return map.trips.map((trip) => {
    const start_at = spot(trip.start);
    const end_at = spot(trip.end);
    const line = [start_at, ...trip.path.map(told), end_at];
    const done = trip.percent / 100;
    const at = trip.now
      ? told(trip.now)
      : {
          x: start_at.x + (end_at.x - start_at.x) * done,
          y: start_at.y + (end_at.y - start_at.y) * done,
        };
    return { ...trip, start_at, end_at, at, line };
  });
}

// Which piece of the line is nearest to a spot.
function nearest(line: Spot[], at: Spot): number {
  const pieces = line.slice(1).map((to, rank) => {
    const from = line[rank] ?? to;
    const [dx, dy] = [to.x - from.x, to.y - from.y];
    const along = ((at.x - from.x) * dx + (at.y - from.y) * dy) / (dx * dx + dy * dy || 1);
    const part = Math.max(0, Math.min(1, along));
    const off = Math.hypot(from.x + dx * part - at.x, from.y + dy * part - at.y);
    return { rank, off };
  });
  return pieces.toSorted((a, b) => a.off - b.off)[0]?.rank ?? 0;
}
