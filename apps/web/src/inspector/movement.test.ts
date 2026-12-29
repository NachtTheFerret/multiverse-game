import { describe, expect, it } from "vitest";

import type { EffectView, PushView } from "#src/generated/protocol";

import { curve, effectLine, factText, pushLine } from "./movement";

const military: PushView = {
  what: "Militarisme",
  scope: "contents",
  sources: [{ entity: { id: "1", name: "Quartier" }, value: "90", weight: "4" }],
  weight: "4",
  strength: "20",
  sensitivity: null,
  amount: "80",
};

describe("pushLine", () => {
  it("shows a single source with its value, level and the strength of the link", () => {
    expect(pushLine(military)).toEqual({
      title: "Militarisme · Quartier",
      amount: "+80",
      detail: "90, niveau 4 × force du lien 20",
      sources: [],
    });
  });

  it("averages a crowd and names who weighs what", () => {
    const line = pushLine({
      ...military,
      what: "Colère",
      scope: "contacts",
      sources: [
        { entity: { id: "2", name: "Bo" }, value: "80", weight: "4" },
        { entity: { id: "3", name: "Cyr" }, value: "0", weight: "0" },
      ],
      weight: "2",
      strength: "-3",
      sensitivity: { name: "Volonté", value: "10", factor: "1" },
      amount: "-6",
    });

    expect(line).toEqual({
      title: "Colère des voisins : moyenne de 2",
      amount: "−6",
      detail: "niveau moyen 2 × force du lien −3 × sensibilité 1 (Volonté 10)",
      sources: ["Bo : niveau 4", "Cyr : niveau 0"],
    });
  });
});

describe("effectLine", () => {
  const charm: EffectView = {
    name: "Force vampirique",
    profiles: ["Vampire"],
    own: true,
    add: "4",
    percent: "10",
    status: "counted",
  };

  it("says what an effect does and who gives it", () => {
    expect(effectLine(charm)).toBe(
      "Force vampirique : +4 et +10 % (profil Vampire, posé sur l'entité)",
    );
  });

  it("says why an effect does not count", () => {
    expect(effectLine({ ...charm, profiles: [], percent: "0", status: "cut" })).toBe(
      "Force vampirique : +4 (posé sur l'entité) · annulé par un autre",
    );
  });
});

describe("factText", () => {
  it("names who did it and the bound that set it off", () => {
    const because = [{ property: "Colère", act: "Coup", at_least: true, value: "70" }];

    expect(factText({ day: 3, act: "Coup", actor: { id: "2", name: "Bo" }, because })).toBe(
      "Bo, colère d'au moins 70",
    );
  });
});

describe("curve", () => {
  it("holds a value until the day it changes, then up to today", () => {
    const history = [
      { day: 1, value: "0" },
      { day: 4, value: "8" },
    ];

    expect(curve(history, 6)).toEqual([
      { day: 1, value: 0 },
      { day: 3, value: 0 },
      { day: 4, value: 8 },
      { day: 6, value: 8 },
    ]);
  });
});
