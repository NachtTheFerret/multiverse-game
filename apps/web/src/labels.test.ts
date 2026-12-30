import { describe, expect, it } from "vitest";

import { labels } from "./labels";

describe("labels.zone", () => {
  it("names a zone by what it does, and a field by its shape", () => {
    expect(labels.zone(4, 100, true, true)).toBe("Anneau de rochers · 4 %");
    expect(labels.zone(4, 100, true, false)).toBe("Champ de rochers · 4 %");
    expect(labels.zone(40, 100, false, false)).toBe("Danger 40 % / jour");
    expect(labels.zone(0, 50, false, true)).toBe("Zone ralentissante (vitesse 50 %)");
    expect(labels.zone(40, 0, true, true)).toBe("Zone infranchissable");
  });
});
