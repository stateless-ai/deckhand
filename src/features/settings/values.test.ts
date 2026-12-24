import { expect, it } from "vitest";
import { linesOf, minutesOf, orNull } from "./values";

it("reads one entry from each line", () => {
  expect(linesOf(" a \n\nb/c\na\n")).toEqual(["a", "b/c"]);
  expect(linesOf("")).toEqual([]);
});

it("reads whole minutes only", () => {
  expect([" 10 ", "0", "007"].map(minutesOf)).toEqual([10, 0, 7]);
  for (const text of ["", "-1", "1.5", "1e3", "ten", "123456"]) {
    expect(minutesOf(text)).toBeNull();
  }
});

it("reads nothing as null", () => {
  expect([" ", " me "].map(orNull)).toEqual([null, "me"]);
});
