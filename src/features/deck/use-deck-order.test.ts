import { renderHook } from "@testing-library/react";
import { expect, it } from "vitest";
import type { Session } from "../../lib/session";
import { demoSessions } from "../../test-data/sessions";
import { useDeckOrder } from "./use-deck-order";

const [first, second, third] = demoSessions(1_800_000_000_000)
  .slice(0, 3)
  .map(
    (session): Session => ({
      ...session,
      status: "working",
      needsYouSince: null,
    }),
  );
if (!first || !second || !third) throw new Error("demo data is too short");

const waiting = (session: Session): Session => ({
  ...session,
  status: "needs_you",
  needsYouSince: 1,
});

function setup(sessions: Session[]) {
  const hook = renderHook(
    (props: { sessions: Session[]; held: boolean }) =>
      useDeckOrder(props.sessions, props.held).map(({ id }) => id),
    { initialProps: { sessions, held: false } },
  );
  return {
    ids: () => hook.result.current,
    update: (next: Session[], held: boolean) =>
      hook.rerender({ sessions: next, held }),
  };
}

it("moves a card that needs you to the front", () => {
  const deck = setup([first, second]);
  const start = deck.ids();
  const last = start[1] === first.id ? first : second;
  const other = last === first ? second : first;
  deck.update([other, waiting(last)], false);
  expect(deck.ids()).toEqual([last.id, other.id]);
});

it("keeps every card in place while held, then catches up", () => {
  const deck = setup([first, second]);
  const start = deck.ids();
  const last = start[1] === first.id ? first : second;
  const other = last === first ? second : first;
  deck.update([other, waiting(last)], true);
  expect(deck.ids()).toEqual(start);
  deck.update([other, waiting(last)], false);
  expect(deck.ids()).toEqual([last.id, other.id]);
});

it("while held, closed cards leave and new ones join at the end", () => {
  const deck = setup([first, second]);
  deck.update([second, waiting(third)], true);
  expect(deck.ids()).toEqual([second.id, third.id]);
  deck.update([second, waiting(third)], false);
  expect(deck.ids()).toEqual([third.id, second.id]);
});
