import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { bringIn, loadBringIn, showInOldTab } from "../../lib/bring-in";
import { openConversation } from "../../lib/details";
import type { Session } from "../../lib/session";
import { demoSessions } from "../../test-data/sessions";
import { Deck } from "./Deck";
import { REST_MS } from "./use-pointer-hold";

vi.mock("../../lib/bring-in", () => ({
  loadBringIn: vi.fn(),
  bringIn: vi.fn(),
  showInOldTab: vi.fn(),
}));
vi.mock("../../lib/details", () => ({ openConversation: vi.fn() }));
vi.mock("../terminal/Terminal", () => ({ Terminal: () => null }));

afterEach(cleanup);

const all = demoSessions(Date.now());
const noop = () => {};

function deck(sessions: Session[], onClose: (id: string) => void = noop) {
  return (
    <Deck
      columns={4}
      onColumnsChange={() => {}}
      onSettings={() => {}}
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
      columns={4}
      onColumnsChange={() => {}}
      onSettings={() => {}}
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

it("shows a session's tab again once it is an agent, or says why not", async () => {
  // The test's window cannot scroll.
  Element.prototype.scrollIntoView = noop;
  vi.mocked(loadBringIn).mockResolvedValue({ leftOut: [], asks: null });
  vi.mocked(bringIn).mockResolvedValue("a1");
  vi.mocked(showInOldTab).mockResolvedValue("Its old tab is busy");
  const claude = all.find(({ tool }) => tool === "claude");
  if (!claude) throw new Error("The demo has a session of Claude Code");
  const place = { kind: "terminal" as const, app: "Ghostty" };
  const session = { ...claude, place };
  const { rerender } = render(deck([session]));
  fireEvent.click(screen.getByRole("button", { name: /^Bring into/ }));
  fireEvent.click(await screen.findByRole("button", { name: "Move" }));
  const agent = { id: "a1", hasEnded: false, outside: null };
  rerender(deck([{ ...session, id: "agent-a1", agent, place: null }]));
  expect(await screen.findByText("Its old tab is busy")).toBeInTheDocument();
  expect(vi.mocked(showInOldTab).mock.calls).toEqual([["a1"]]);
  fireEvent.click(screen.getByRole("button", { name: "OK" }));
  expect(screen.queryByText("Its old tab is busy")).toBeNull();
});

it("opens a conversation from its title and with Enter", async () => {
  vi.mocked(openConversation).mockReset().mockResolvedValue();
  const [claude, codex] = (["claude", "codex"] as const).map((tool) => {
    const session = all.find((one) => one.tool === tool);
    if (!session) throw new Error("No such demo session");
    return session;
  });
  if (!claude || !codex) throw new Error("No sessions");
  const real = (
    <Deck
      columns={4}
      onColumnsChange={() => {}}
      onSettings={() => {}}
      sessions={[claude, codex]}
      isDemo={false}
      onClose={noop}
      onTryDemo={noop}
      onLeaveDemo={noop}
    />
  );
  const { rerender } = render(real);
  const card = (id: string) => {
    const found = document.querySelector(`[data-id="${id}"]`);
    if (!found) throw new Error("No such card");
    return found;
  };
  fireEvent.click(screen.getByRole("button", { name: claude.title }));
  fireEvent.keyDown(card(claude.id), { key: "Enter" });
  expect(vi.mocked(openConversation).mock.calls).toEqual([
    [claude.id],
    [claude.id],
  ]);

  // Codex has none that can be read, and made-up sessions have none at all.
  fireEvent.keyDown(card(codex.id), { key: "Enter" });
  expect(screen.queryByRole("button", { name: codex.title })).toBeNull();
  rerender(deck([claude]));
  fireEvent.keyDown(card(claude.id), { key: "Enter" });
  expect(screen.queryByRole("button", { name: claude.title })).toBeNull();
  expect(openConversation).toHaveBeenCalledTimes(2);

  rerender(real);
  vi.mocked(openConversation).mockRejectedValue("Nothing was asked yet");
  fireEvent.click(screen.getByRole("button", { name: claude.title }));
  expect(await screen.findByText("Nothing was asked yet")).toBeInTheDocument();
});
