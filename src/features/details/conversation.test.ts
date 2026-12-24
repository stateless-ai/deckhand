import { expect, it } from "vitest";
import type { Entry } from "../../lib/details";
import { withOlder, withUpdate } from "./conversation";
import { numbered } from "./lines";

const said = (id: number, text = String(id)): Entry => ({
  id,
  kind: "reply",
  text,
});
const page = (edition: number, ...entries: Entry[]) => ({ edition, entries });

it("adds new entries and replaces changed ones", () => {
  const start = withUpdate(null, page(1, said(5), said(6)));
  const next = withUpdate(start, page(1, said(6, "changed"), said(7)));
  expect(next.entries).toEqual([said(5), said(6, "changed"), said(7)]);
  // What did not change stays the same object, so it is not drawn again.
  expect(next.entries[0]).toBe(start.entries[0]);
  expect(withUpdate(next, page(1))).toBe(next);
});

it("leaves out changes of entries that are not shown yet", () => {
  const start = withUpdate(null, page(1, said(5)));
  expect(withUpdate(start, page(1, said(2), said(6))).entries).toEqual([
    said(5),
    said(6),
  ]);
});

it("begins again when everything was read anew", () => {
  const start = withUpdate(null, page(1, said(5), said(6)));
  expect(withUpdate(start, page(2, said(0)))).toEqual(page(2, said(0)));
});

it("starts from nothing", () => {
  const start = withUpdate(null, page(0));
  expect(withUpdate(start, page(0, said(0))).entries).toEqual([said(0)]);
});

it("puts older entries in front, but only where they fit", () => {
  const start = page(1, said(5));
  expect(withOlder(start, page(1, said(3), said(4))).entries).toEqual([
    said(3),
    said(4),
    said(5),
  ]);
  expect(withOlder(start, page(2, said(4)))).toBe(start);
  expect(withOlder(start, page(1, said(2)))).toBe(start);
  expect(withOlder(start, page(1))).toBe(start);
});

it("numbers the lines of a change in the old and the new file", () => {
  const lines = [" a", "-b", "+c", "+", " d", "\\ No newline at end of file"];
  const found = numbered({ oldStart: 3, newStart: 9, lines });
  expect(
    found.map(({ kind, before, after, text }) => [kind, before, after, text]),
  ).toEqual([
    ["same", 3, 9, "a"],
    ["removed", 4, null, "b"],
    ["added", null, 10, "c"],
    ["added", null, 11, ""],
    ["same", 5, 12, "d"],
    ["remark", null, null, "No newline at end of file"],
  ]);
});
