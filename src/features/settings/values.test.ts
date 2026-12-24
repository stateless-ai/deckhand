import { expect, it } from "vitest";
import { linesOf, orNull } from "./values";

it("reads one entry from each line", () => {
  expect(linesOf(" a \n\nb/c\na\n")).toEqual(["a", "b/c"]);
  expect(linesOf("")).toEqual([]);
});

it("reads nothing as null", () => {
  expect([" ", " me "].map(orNull)).toEqual([null, "me"]);
});
