import { expect, it } from "vitest";
import { cardGrid } from "./card-grid";

/** What the window leaves for cards at the size it opens at. */
const usual = { width: 1180, height: 730 };

it.each([
  { count: 4, wanted: 2, columns: 2 },
  { count: 4, wanted: 3, columns: 3 },
  { count: 4, wanted: 4, columns: 4 },
  { count: 5, wanted: 2, columns: 2 },
  { count: 5, wanted: 4, columns: 4 },
  { count: 12, wanted: 4, columns: 4 },
  // There is nothing to put in the others.
  { count: 1, wanted: 3, columns: 1 },
  { count: 2, wanted: 3, columns: 2 },
] as const)(
  "shows $count cards in $columns columns when $wanted are wanted",
  ({ count, wanted, columns }) => {
    expect(cardGrid({ ...usual, count, wanted })).toEqual({
      columns,
      scrolls: false,
    });
  },
);

it.each([12, 30])(
  "scrolls instead of squeezing %i cards into 3 columns",
  (count) => {
    expect(cardGrid({ ...usual, count, wanted: 3 })).toEqual({
      columns: 3,
      scrolls: true,
    });
  },
);

it("uses fewer columns in a narrow window, down to one", () => {
  const cards = { count: 6, wanted: 4, height: 730 } as const;
  expect(cardGrid({ ...cards, width: 700 }).columns).toBe(2);
  expect(cardGrid({ ...cards, width: 400 }).columns).toBe(1);
  expect(cardGrid({ ...cards, width: 0 }).columns).toBe(1);
});

it("makes room for all cards when the window grows", () => {
  const cards = { count: 16, wanted: 4, width: 1800 } as const;
  expect(cardGrid({ ...cards, height: 730 }).scrolls).toBe(true);
  expect(cardGrid({ ...cards, height: 1000 }).scrolls).toBe(false);
});
