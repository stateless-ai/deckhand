import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import type { Session } from "../../lib/session";
import { demoSessions } from "../../test-data/sessions";
import { Deck } from "./Deck";
import { REST_MS } from "./use-pointer-hold";

afterEach(cleanup);

const all = demoSessions(Date.now());
const noop = () => {};

function deck(sessions: Session[], onClose: (id: string) => void = noop) {
  return (
    <Deck
      sessions={sessions}
      isDemo
      onClose={onClose}
      onTryDemo={noop}
      onLeaveDemo={noop}
    />
  );
}

const ids = () =>
  Array.from(document.querySelectorAll("[data-id]"), (card) =>
    card.getAttribute("data-id"),
  );

it("shows every session, longest wait first", () => {
  render(deck(all));
  expect(ids()).toHaveLength(all.length);
  expect(ids().slice(0, 3)).toEqual(["demo-3", "demo-2", "demo-5"]);
  expect(screen.getByText("Demo data")).toBeInTheDocument();
});

it("offers demo mode when there are no sessions", () => {
  const onTryDemo = vi.fn();
  render(
    <Deck
      sessions={[]}
      isDemo={false}
      onClose={noop}
      onTryDemo={onTryDemo}
      onLeaveDemo={noop}
    />,
  );
  fireEvent.click(screen.getByRole("button", { name: "Try demo mode" }));
  expect(onTryDemo).toHaveBeenCalledOnce();
});

it("holds moves while the pointer is over the deck", () => {
  const { rerender } = render(deck(all));
  const before = ids();
  const changed = all.map(
    (session): Session =>
      session.id === "demo-7"
        ? { ...session, status: "needs_you", needsYouSince: 1 }
        : session,
  );
  fireEvent.pointerMove(screen.getByRole("main"));
  rerender(deck(changed));
  expect(ids()).toEqual(before);
  fireEvent.pointerLeave(screen.getByRole("main"));
  expect(ids()[0]).toBe("demo-7");
});

it("stops holding when the pointer rests on the deck", () => {
  vi.useFakeTimers();
  try {
    const { rerender } = render(deck(all));
    const before = ids();
    fireEvent.pointerMove(screen.getByRole("main"));
    rerender(
      deck(
        all.map(
          (session): Session =>
            session.id === "demo-7"
              ? { ...session, status: "needs_you", needsYouSince: 1 }
              : session,
        ),
      ),
    );
    act(() => vi.advanceTimersByTime(REST_MS - 1));
    expect(ids()).toEqual(before);
    act(() => vi.advanceTimersByTime(1));
    expect(ids()[0]).toBe("demo-7");
  } finally {
    vi.useRealTimers();
  }
});

it("keeps one card in the Tab order and moves it with the arrow keys", () => {
  render(deck(all));
  const cards = Array.from(document.querySelectorAll<HTMLElement>("[data-id]"));
  const [first, second] = cards;
  if (!first || !second) throw new Error("expected cards");
  expect(cards.filter((card) => card.tabIndex === 0)).toEqual([first]);
  first.focus();
  fireEvent.keyDown(first, { key: "ArrowRight" });
  expect(second).toHaveFocus();
  expect(cards.filter((card) => card.tabIndex === 0)).toEqual([second]);
});

it("closing a card reports it and moves focus to the next one", () => {
  const onClose = vi.fn();
  render(deck(all, onClose));
  const [first, second] = document.querySelectorAll<HTMLElement>("[data-id]");
  const button = first?.querySelector<HTMLElement>('[aria-label^="Remove"]');
  if (!button) throw new Error("expected a close button");
  fireEvent.click(button);
  expect(onClose).toHaveBeenCalledExactlyOnceWith("demo-3");
  expect(second).toHaveFocus();
});
