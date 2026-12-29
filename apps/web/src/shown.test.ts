import { expect, it } from "vitest";

import { shown } from "./shown";

it("writes one decimal at most, with a comma and a true minus sign", () => {
  expect(["40", "56.853", "-5", "1250", "-0.02"].map(shown)).toEqual([
    "40",
    "56,9",
    "−5",
    "1250",
    "0",
  ]);
});
