import { expect, it } from "vitest";
import { cardGrid } from "./card-grid";

/** What the window leaves for cards at the size it opens at. */
const usual = { width: 1180, height: 730 };

it.each([
  { count: 1, most: 3, columns: 1 },
  { count: 2, most: 3, columns: 2 },
  { count: 3, most: 3, columns: 3 },
  { count: 4, most: 3, columns: 2 },
  { count: 5, most: 3, columns: 3 },
  { count: 6, most: 3, columns: 3 },
  { count: 8, most: 4, columns: 4 },
  { count: 7, most: 4, columns: 4 },
  { count: 12, most: 4, columns: 4 },
] as const)(
  "fits $count cards in $columns of at most $most columns",
  ({ count, most, columns }) => {
    expect(cardGrid({ ...usual, count, most })).toEqual({
      columns,
      scrolls: false,
    });
  },
);

it.each([12, 30])(
  "scrolls instead of squeezing %i cards into 3 columns",
  (count) => {
    expect(cardGrid({ ...usual, count, most: 3 })).toEqual({
      columns: 3,
      scrolls: true,
    });
  },
);

it("uses fewer columns in a narrow window, down to one", () => {
  const cards = { count: 6, most: 4, height: 730 } as const;
  expect(cardGrid({ ...cards, width: 700 }).columns).toBe(2);
  expect(cardGrid({ ...cards, width: 400 }).columns).toBe(1);
  expect(cardGrid({ ...cards, width: 0 }).columns).toBe(1);
});

it("makes room for all cards when the window grows", () => {
  const cards = { count: 16, most: 4, width: 1800 } as const;
  expect(cardGrid({ ...cards, height: 730 }).scrolls).toBe(true);
  expect(cardGrid({ ...cards, height: 1000 }).scrolls).toBe(false);
});
