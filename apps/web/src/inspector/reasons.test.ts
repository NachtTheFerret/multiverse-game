import { describe, expect, it } from "vitest";

import type { StepView, ValueView } from "#src/generated/protocol";
import { isLimited, reasonBoxes } from "./reasons";

const piety = (value: string, steps: StepView[]): ValueView => ({
  property: "1",
  name: "Piété",
  is_bar: true,
  of_body: false,
  value,
  min: "-100",
  max: "30",
  steps,
});

const home = (name: string, value: string | null): StepView => ({
  source: "home",
  place: { home: { id: "2", name }, own: null, profiles: [{ profile: "Ville", value }] },
});

const fromTheTown = [
  { source: "own", value: null },
  { source: "birth", answers: [{ profile: "Elfe", value: null }] },
  home("Quartier", null),
  home("Ville", "30"),
] satisfies StepView[];

describe("reasonBoxes", () => {
  it("shows the source that answered and leaves the rest unasked", () => {
    const boxes = reasonBoxes(piety("30", fromTheTown), "Aria", "Elfe");

    expect(boxes.map((box) => box.state)).toEqual(["asked", "asked", "answered", "skipped"]);
    expect(boxes[2]?.lines).toEqual(["Quartier : rien", "Ville (profil Ville) : 30"]);
  });

  it("says an entity with no home lives nowhere once the default is reached", () => {
    const steps: StepView[] = [
      { source: "own", value: null },
      { source: "birth", answers: [] },
      { source: "default", answer: { profile: "Personnage", value: null } },
    ];

    const boxes = reasonBoxes(piety("0", steps), "Bo", "Personnage");

    expect(boxes[2]?.lines).toEqual(["ne vit nulle part"]);
    expect(boxes[3]).toMatchObject({ state: "answered", lines: ["Personnage : 0"] });
  });
});

describe("isLimited", () => {
  it("tells when the limits lowered what the source said", () => {
    const steps: StepView[] = [{ source: "own", value: "40" }];

    expect(isLimited(piety("30", steps))).toBe(true);
    expect(isLimited(piety("40", steps))).toBe(false);
  });
});
