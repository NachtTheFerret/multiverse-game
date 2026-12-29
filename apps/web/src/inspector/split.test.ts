import { describe, expect, it } from "vitest";

import { splitSays } from "./split";

const split = { below: 0, above: 0, needed: 500, bound: "45", full: false, splits: true };

describe("splitSays", () => {
  it("says who is missing", () => {
    expect(splitSays(split)).toBe("Non : personne n'est sous −45.");
    expect(splitSays({ ...split, below: 600 })).toBe("Non : personne n'est au-dessus de +45.");
  });

  it("says that a bar splits no group, however divided", () => {
    expect(splitSays({ ...split, below: 600, above: 700, splits: false })).toBe(
      "Non : cette barre ne coupe pas les groupes.",
    );
  });

  it("says how many it takes when a camp is too small", () => {
    expect(splitSays({ ...split, below: 40, above: 600 })).toBe(
      "Non : 40 sous −45 et 600 au-dessus de +45, il en faut 500 de chaque côté.",
    );
  });

  it("says that it splits, unless the place is full", () => {
    const divided = { ...split, below: 600, above: 700 };
    expect(splitSays(divided)).toBe(
      "Oui, au prochain contrôle : 600 sous −45 et 700 au-dessus de +45.",
    );
    expect(splitSays({ ...divided, full: true })).toBe("Non : il y a déjà trop de groupes ici.");
  });
});
