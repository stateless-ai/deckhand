import { expect, it } from "vitest";
import { isArrowKey, nextIndex } from "./navigation";

// Eight cards in three columns: 0 1 2 / 3 4 5 / 6 7
it.each([
  ["ArrowRight", 0, 1],
  ["ArrowRight", 2, 3],
  ["ArrowRight", 7, 7],
  ["ArrowLeft", 3, 2],
  ["ArrowLeft", 0, 0],
  ["ArrowDown", 1, 4],
  ["ArrowDown", 5, 7],
  ["ArrowDown", 6, 6],
  ["ArrowUp", 4, 1],
  ["ArrowUp", 2, 2],
] as const)("%s from card %i goes to card %i", (key, from, to) => {
  expect(nextIndex(key, from, 8, 3)).toBe(to);
});

it("moves one card at a time in a single column", () => {
  expect(nextIndex("ArrowDown", 0, 3, 1)).toBe(1);
  expect(nextIndex("ArrowDown", 2, 3, 1)).toBe(2);
});

it("recognises only arrow keys", () => {
  expect(isArrowKey("ArrowUp")).toBe(true);
  expect(isArrowKey("Enter")).toBe(false);
});
