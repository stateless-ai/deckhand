import { expect, it } from "vitest";
import { orNull } from "./values";

it("reads nothing as null", () => {
  expect([" ", " me "].map(orNull)).toEqual([null, "me"]);
});
