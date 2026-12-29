import { describe, expect, it } from "vitest";

import type { StepView, ValueView } from "#src/generated/protocol";
import { reasonBoxes } from "./reasons";

const piety = (value: string, steps: StepView[]): ValueView => ({
  property: "1",
  name: "Piété",
  is_bar: true,
  bar_bounds: ["-100", "100"],
  of_body: false,
  value,
  min: "-100",
  max: "30",
  limited: false,
  steps,
  movement: {
    rest: value,
    moment: value,
    speed: "4",
    most: "4",
    target: value,
    pushes: [],
    total: "0",
    effects: [],
    thresholds: [],
    history: [],
  },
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
    expect(boxes[2]?.lines).toEqual([
      { text: "Quartier : rien" },
      { text: "Ville (profil Ville) : ", value: "30" },
    ]);
  });

  it("says an entity with no home lives nowhere once the default is reached", () => {
    const steps: StepView[] = [
      { source: "own", value: null },
      { source: "birth", answers: [] },
      { source: "default", answer: { profile: "Personnage", value: "0" } },
    ];

    const boxes = reasonBoxes(piety("0", steps), "Bo", "Personnage");

    expect(boxes[2]?.lines).toEqual([{ text: "ne vit nulle part" }]);
    expect(boxes[3]).toMatchObject({
      state: "answered",
      lines: [{ text: "Personnage : ", value: "0" }],
    });
  });

  it("adds the profile that gave a property after birth, before the home", () => {
    const steps: StepView[] = [
      { source: "own", value: null },
      { source: "birth", answers: [] },
      { source: "brought", answers: [{ profile: "Relique", value: "70" }] },
    ];

    const boxes = reasonBoxes(piety("70", steps), "Bo", "Maison");

    expect(boxes[2]).toMatchObject({
      state: "answered",
      title: "Profil qui l'apporte : Relique",
      lines: [{ text: "Relique : ", value: "70" }],
    });
  });
});
