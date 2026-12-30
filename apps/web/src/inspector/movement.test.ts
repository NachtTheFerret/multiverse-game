import { describe, expect, it } from "vitest";

import type { EffectView, PushView } from "#src/generated/protocol";
import { labels } from "../labels";

import {
  bound,
  curve,
  days,
  effectLine,
  effectSum,
  factText,
  pushLine,
  pushLines,
  roomy,
  spot,
  steps,
  targetSum,
  valueOn,
} from "./movement";

const military: PushView = {
  link: "guerre",
  what: "Militarisme",
  scope: "contents",
  sources: [{ entity: { id: "1", name: "Quartier" }, value: "90", weight: "4" }],
  weight: "4",
  strength: "20",
  sensitivity: null,
  place: null,
  amount: "80",
  worn: "0",
};

describe("pushLine", () => {
  it("shows a single source with its value, level and the strength of the link", () => {
    expect(pushLine(military)).toEqual({
      title: "Militarisme · Quartier",
      amount: "+80",
      detail: "90, niveau 4 × force du lien 20",
      sources: [],
      others: 0,
    });
  });

  it("says what getting used to it takes off, or what it adds as it gets worse", () => {
    const used = pushLine({ ...military, amount: "56", worn: "-24" });
    const worse = pushLine({ ...military, amount: "95", worn: "15" });
    const soothing = pushLine({ ...military, amount: "-6", worn: "4" });

    expect([used.detail, worse.detail, soothing.detail]).toEqual([
      "90, niveau 4 × force du lien 20 · habitude −24",
      "90, niveau 4 × force du lien 20 · aggravation +15",
      "90, niveau 4 × force du lien 20 · habitude +4",
    ]);
    expect(pushLine({ ...military, worn: "-0.01" }).detail).toBe("90, niveau 4 × force du lien 20");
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
      others: 0,
    });
  });

  it("says what the place of the contacts lets through", () => {
    const line = pushLine({
      ...military,
      place: { at: { id: "4", name: "Taverne" }, name: "Contact", value: "150", factor: "1.5" },
    });

    expect(line.detail).toBe("90, niveau 4 × force du lien 20 × lieu 1,5 (Taverne : Contact 150)");
  });

  it("counts the sources past the tenth rather than naming them", () => {
    const sources = Array.from({ length: 12 }, (_, at) => ({
      entity: { id: `${at}`, name: `N${at}` },
      value: "0",
      weight: "0",
    }));

    const line = pushLine({ ...military, scope: "contacts", sources });

    expect([line.sources.length, line.others]).toEqual([10, 2]);
  });
});

describe("effectLine", () => {
  const charm: EffectView = {
    name: "Force vampirique",
    profiles: ["Vampire"],
    own: true,
    places: [],
    add: "4",
    percent: "10",
    status: "counted",
    cut_by: [],
  };

  it("says what an effect does and who gives it", () => {
    expect(effectLine(charm)).toBe(
      "Force vampirique : +4 et +10 % (profil Vampire, posé sur l'entité)",
    );
  });

  it("names the place that gives it, and says one that is for others", () => {
    const air = { ...charm, profiles: [], own: false, places: ["Ville"], percent: "0" };
    expect(effectLine(air)).toBe("Force vampirique : +4 (lieu : Ville)");
    expect(effectLine({ ...charm, profiles: [], percent: "0", status: "elsewhere" })).toBe(
      "Force vampirique : +4 (posé sur l'entité) · agit sur d'autres",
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
    const because = [{ property: "Colère", act: "Coup", at_least: true, risk: false, value: "70" }];

    const bo = { id: "2", name: "Bo" };
    const fact = { day: 3, act: "Coup", actor: bo, against: null, members: null, because };

    expect(factText(fact)).toBe("Bo, colère d'au moins 70");
    expect(factText({ ...fact, against: { id: "3", name: "Port" } })).toBe(
      "Bo, contre Port, colère d'au moins 70",
    );
    expect(factText({ ...fact, members: 18 })).toBe(
      "Bo, 18 passages à l'acte, colère d'au moins 70",
    );
  });
});

describe("bound", () => {
  it("says where a risk starts apart from a bound", () => {
    const risk = { property: "Colère", act: "Coup", risk: true, value: "50" };

    expect([bound({ ...risk, at_least: true }), bound({ ...risk, at_least: false })]).toEqual([
      "colère au-delà de 50",
      "colère en deçà de 50",
    ]);
  });

  it("names the line of a risk on a curve", () => {
    expect(labels.boundOf("Coup", "50", true)).toBe("risque « Coup » dès 50");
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

describe("the marks of a curve", () => {
  it("writes a day out of five, and the first and last", () => {
    expect(days(1, 35)).toEqual([1, 5, 10, 15, 20, 25, 30, 35]);
    expect(days(1, 1)).toEqual([1]);
  });

  it("leaves out a day that would be written over the first or the last", () => {
    expect(days(139, 538)).toEqual([139, 200, 250, 300, 350, 400, 450, 500, 538]);
  });

  it("gives the last day, written to the left of its place, more room", () => {
    expect(days(626, 1025)).toEqual([626, 700, 750, 800, 850, 900, 950, 1025]);
  });

  it("names a mark only where its name has room, the latest first", () => {
    expect(roomy([40, 100, 130, 200], [50, 50, 50, 50])).toEqual([false, false, true, true]);
    expect(roomy([60, 80, 140], [50, 50, 50])).toEqual([false, true, true]);
    expect(roomy([140, 80, 60], [50, 50, 50])).toEqual([true, true, false]);
    expect(roomy([], [])).toEqual([]);
  });

  it("writes four steps up from zero, and those below that are needed", () => {
    expect(steps(0, 100)).toEqual([0, 25, 50, 75, 100]);
    expect(steps(-30, 100)).toEqual([-25, 0, 25, 50, 75, 100]);
    // A bar that goes much further down than up does not crowd the picture.
    expect(steps(-100, 10)).toEqual([-100, -75, -50, -25, 0]);
  });

  it("finds the value of a day", () => {
    const points = [
      { day: 1, value: 0 },
      { day: 4, value: 8 },
    ];

    expect(valueOn(points, 3)).toBe(0);
    expect(valueOn(points, 9)).toBe(8);
  });
});

describe("targetSum", () => {
  it("adds what is pushed to the value at rest, even when it is nothing", () => {
    expect(targetSum("60", "38", "98")).toBe("60 + 38 = 98");
    expect(targetSum("20", "0", "20")).toBe("20 + 0 = 20");
    expect(targetSum("20", "-5", "15")).toBe("20 − 5 = 15");
  });

  it("says when the limits bring the target back", () => {
    expect(targetSum("60", "50", "100")).toBe("60 + 50 = 110, ramené à 100 par ses limites");
  });
});

describe("effectSum", () => {
  const vampire: EffectView = {
    name: "Force vampirique",
    profiles: ["Vampire"],
    own: false,
    places: [],
    add: "4",
    percent: "10",
    status: "counted",
    cut_by: [],
  };

  it("writes the sum of the effects that count", () => {
    const cut: EffectView = { ...vampire, add: "50", status: "cut" };

    expect(effectSum([vampire, cut], "12", "17.6")).toBe("(12 + 4) × 110 % = 17,6");
  });

  it("says when the limits bring the result back", () => {
    const curse: EffectView = { ...vampire, add: "-20", percent: "0" };

    expect(effectSum([curse], "12", "0")).toBe("(12 − 20) = −8, ramené à 0 par ses limites");
  });

  it("writes nothing when no effect counts", () => {
    expect(effectSum([], "12", "12")).toBeNull();
  });
});

describe("the name of a level", () => {
  const rising = [
    { day: 1, value: 60 },
    { day: 80, value: 66 },
  ];

  it("stays at the left on its preferred side when the curve is clear of it", () => {
    expect(spot(rising, 90, 100, [false, true])).toEqual({ right: false, above: false });
  });

  it("goes over its line when the curve runs under it at both ends", () => {
    const sawtooth = [
      { day: 1, value: 60 },
      { day: 7, value: 71 },
      { day: 8, value: 25 },
      { day: 67, value: 71 },
      { day: 68, value: 25 },
      { day: 80, value: 60 },
    ];

    expect(spot(sawtooth, 70, 100, [false, true])).toEqual({ right: false, above: true });
  });

  it("goes to the other end when the curve fills the left one", () => {
    const falling = [
      { day: 1, value: 80 },
      { day: 80, value: 0 },
    ];

    expect(spot(falling, 75, 100, [false])).toEqual({ right: true, above: false });
  });
});

describe("two pushes that would read the same", () => {
  it("say which link each is, and leave the others alone", () => {
    const fear = { ...military, what: "Horreur" };

    const titles = pushLines([military, { ...military, link: "tambours" }, fear]).map(
      (line) => line.title,
    );

    expect(titles).toEqual([
      "Militarisme · Quartier (lien « guerre »)",
      "Militarisme · Quartier (lien « tambours »)",
      "Horreur · Quartier",
    ]);
  });
});

describe("a cancelled effect", () => {
  it("names what cancels it", () => {
    const line = effectLine({
      name: "Garde solaire",
      profiles: [],
      own: true,
      places: [],
      add: "3",
      percent: "0",
      status: "cut",
      cut_by: ["Eau bénite"],
    });

    expect(line).toContain("· annulé par « Eau bénite »");
  });
});
