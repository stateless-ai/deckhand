import { expect, it } from "vitest";
import { firstColumn, firstRow } from "./part";

/** A screen, with a letter for each row that has text. */
const screen = (rows: string) => Array.from(rows, (row) => row !== ".");

it("shows the last rows, where the prompt is", () => {
  expect(firstRow(screen("aaaaaaaaaa"), 4, false)).toBe(6);
  expect(firstRow(screen("aaaaaa.a.p"), 4, false)).toBe(6);
  expect(firstRow(screen("aaa"), 4, false)).toBe(0);
  expect(firstRow([], 4, false)).toBe(0);
});

it("shows the text when only the prompt is down there", () => {
  expect(firstRow(screen("ab.......p"), 4, false)).toBe(0);
  expect(firstRow(screen("aaaaab.......p"), 4, false)).toBe(2);
  // Nothing else to show.
  expect(firstRow(screen(".........p"), 4, false)).toBe(6);
});

it("shows the prompt to someone who types", () => {
  expect(firstRow(screen("ab.......p"), 4, true)).toBe(6);
});

it("keeps the cursor in view", () => {
  expect(firstColumn(0, 100)).toBe(0);
  expect(firstColumn(92, 100)).toBe(0);
  expect(firstColumn(93, 100)).toBe(1);
  expect(firstColumn(200, 100)).toBe(108);
  expect(firstColumn(20, 10)).toBe(12);
});
