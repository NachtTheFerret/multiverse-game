import { describe, expect, it } from "vitest";

import type { BodyView, MapView } from "#src/generated/protocol";

import { MAP, placeBodies, placeTrips, placeZones, splitAt } from "./map-layout";

const body = (id: string, held: string | null, radius_km: number, turn: number): BodyView => ({
  id,
  name: id,
  around: held,
  radius_km,
  turn,
  holds: false,
});

const bodies = [
  body("sun", null, 0, 0),
  body("station", "sun", 250_000_000, 500),
  body("planet", "sun", 150_000_000, 0),
  body("moon", "planet", 400_000, 250),
];

describe("placeBodies", () => {
  const placed = new Map(placeBodies(bodies).map((each) => [each.id, each]));

  it("spreads the circles by distance, not to scale", () => {
    expect([placed.get("planet")?.circle, placed.get("station")?.circle]).toEqual([200, 400]);
    expect(placed.get("sun")).toMatchObject({ x: MAP.width / 2, y: MAP.height / 2 });
  });

  it("puts a moon beside its planet, a quarter of a turn up", () => {
    const planet = placed.get("planet");
    const moon = placed.get("moon");

    expect(moon?.x).toBeCloseTo(planet?.x ?? 0);
    expect(moon?.y).toBeCloseTo((planet?.y ?? 0) - 40);
  });
});

describe("placeTrips", () => {
  it("draws the way to where the end will be, as far as its time has gone", () => {
    const map: MapView = {
      system: 0,
      systems: [0],
      bodies,
      zones: [],
      ships: [],
      trips: [
        {
          traveller: { id: "ship", name: "ship" },
          from: { id: "planet", name: "planet" },
          to: { id: "station", name: "station" },
          start: { body: "planet", turn: 0 },
          end: { body: "station", turn: 500 },
          departs_day: 1,
          arrives_day: 5,
          percent: 50,
          distance_km: 1,
          path: [],
          now: null,
          speed_kmh: null,
          people: 0,
          aboard: [],
        },
      ],
    };

    const [trip] = placeTrips(map, placeBodies(bodies));

    expect(trip?.start_at.x).toBeCloseTo(900);
    expect(trip?.end_at.x).toBeCloseTo(300);
    expect(trip?.at.x).toBeCloseTo(600);
  });
});

const point = (turn: number) => ({ around: "sun", radius_km: 75_000_000, turn });

describe("placeTrips on a curved way", () => {
  it("follows the points of the way and stands where the world says, turned along it", () => {
    const map: MapView = {
      system: 0,
      systems: [0],
      bodies,
      zones: [],
      ships: [],
      trips: [
        {
          traveller: { id: "ship", name: "ship" },
          from: null,
          to: { id: "station", name: "station" },
          start: { body: "planet", turn: 0 },
          end: { body: "station", turn: 500 },
          departs_day: 1,
          arrives_day: 5,
          percent: 10,
          distance_km: 1,
          path: [point(250)],
          now: point(250),
          speed_kmh: null,
          people: 0,
          aboard: [],
        },
      ],
    };

    const [trip] = placeTrips(map, placeBodies(bodies));

    const up = { x: MAP.width / 2, y: MAP.height / 2 - 100 };
    expect(trip?.line).toHaveLength(3);
    expect(trip?.line[1]?.x).toBeCloseTo(up.x);
    expect(trip?.line[1]?.y).toBeCloseTo(up.y);
    expect(trip?.at.y).toBeCloseTo(up.y);
  });
});

describe("placeZones", () => {
  it("draws a zone in step with the circles round its body", () => {
    const zone = {
      around: "sun",
      inner_km: 0,
      outer_km: 75_000_000,
      pace: 100,
      danger: 40,
      rock: false,
    };

    const [placed] = placeZones([zone], placeBodies(bodies));

    expect(placed).toMatchObject({ x: MAP.width / 2, y: MAP.height / 2, inner: 0, outer: 100 });
  });
});

describe("placeZones round a lone body", () => {
  it("draws a ring with a hole that can be seen", () => {
    const zone = { around: "station", inner_km: 500_000, outer_km: 2_500_000, pace: 100 };
    const lone = placeBodies([body("station", null, 0, 0)]);

    const [ring] = placeZones([{ ...zone, danger: 4, rock: true }], lone);

    expect(ring?.outer).toBe(68);
    expect(ring?.inner).toBeCloseTo(68 * 0.45);
  });
});

describe("placeZones with two round a lone body", () => {
  it("keeps the narrower one inside the wider", () => {
    const zone = { around: "station", inner_km: 0, pace: 100, danger: 4, rock: false };
    const lone = placeBodies([body("station", null, 0, 0)]);

    const zones = [
      { ...zone, outer_km: 2_000_000 },
      { ...zone, outer_km: 1_500_000 },
    ];

    expect(placeZones(zones, lone).map((each) => each.outer)).toEqual([68, 51]);
  });
});

describe("splitAt", () => {
  it("cuts the way at the traveller, on the piece it is on", () => {
    const line = [
      { x: 0, y: 0 },
      { x: 10, y: 0 },
      { x: 10, y: 10 },
    ];

    const [done, left] = splitAt(line, { x: 10, y: 5 });

    expect(done).toEqual([...line.slice(0, 2), { x: 10, y: 5 }]);
    expect(left).toEqual([{ x: 10, y: 5 }, line[2]]);
  });
});
