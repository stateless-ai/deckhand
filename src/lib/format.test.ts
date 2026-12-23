import { expect, it } from "vitest";
import { formatWait } from "./format";

const cases: Array<[ms: number, expected: string]> = [
  [0, "<1m"],
  [59_999, "<1m"],
  [60_000, "1m"],
  [119_999, "1m"],
  [720_000, "12m"],
  [3_599_999, "59m"],
  [3_600_000, "1h"],
  [10_800_000, "3h"],
  [86_399_999, "23h"],
  [86_400_000, "1d"],
  [172_800_000, "2d"],
  [-5_000, "<1m"],
  [Number.NaN, "<1m"],
  [Number.POSITIVE_INFINITY, "<1m"],
];

it.each(cases)("formatWait(%o) returns %o", (ms, expected) => {
  expect(formatWait(ms)).toBe(expected);
});
