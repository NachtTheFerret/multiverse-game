import { describe, expect, it } from "vitest";

import { along, disc, placeLabels } from "./map-labels";

const wanted = (key: string, x: number, y: number) => ({
  key,
  text: "Station d'essai",
  size: 20,
  clear: 12,
  x,
  y,
});

describe("placeLabels", () => {
  it("writes a second name of one point somewhere else", () => {
    const written = placeLabels([wanted("a", 700, 450), wanted("b", 700, 450)], []);

    expect(written.get("a")).toMatchObject({ anchor: "start", x: 718 });
    expect(written.get("b")).toMatchObject({ anchor: "end", x: 682 });
  });

  it("keeps off the marks and inside the drawing", () => {
    const written = placeLabels([wanted("a", 20, 450)], [disc({ x: 100, y: 450 }, 40)]);

    expect(written.get("a")?.anchor).not.toBe("end");
    expect(written.get("a")?.y).not.toBeCloseTo(456);
  });

  it("keeps off a line", () => {
    const line = along([
      { x: 700, y: 450 },
      { x: 1100, y: 450 },
    ]);

    const written = placeLabels([wanted("a", 700, 450)], line);

    expect(written.get("a")?.anchor).toBe("end");
  });
});
