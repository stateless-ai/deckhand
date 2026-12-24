import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { App } from "./App";
import { APP_NAME } from "./lib/app";
import type { DeckState } from "./lib/deck-bridge";
import { demoSessions } from "./test-data/sessions";

const empty: DeckState = { isDemo: false, sessions: [], problems: [] };
const demo: DeckState = {
  isDemo: true,
  sessions: demoSessions(Date.now()),
  problems: [],
};

/** Stands in for the Rust side. Returns the commands it was sent. */
function fakeCore(deck: unknown) {
  const commands = vi.fn();
  mockIPC(
    (command, args) => {
      commands(command, args);
      if (command === "can_turn_on_alerts") return true;
      return command === "get_deck" ? deck : null;
    },
    { shouldMockEvents: true },
  );
  return commands;
}

afterEach(() => {
  cleanup();
  clearMocks();
  vi.restoreAllMocks();
});

it("starts empty, and shows the deck Rust sends", async () => {
  const commands = fakeCore(empty);
  render(<App />);
  expect(screen.getByRole("heading", { name: APP_NAME })).toBeInTheDocument();
  expect(screen.queryByText("Demo data")).not.toBeInTheDocument();
  await vi.waitFor(() =>
    expect(commands).toHaveBeenCalledWith("get_deck", expect.anything()),
  );
  fireEvent.click(screen.getByRole("button", { name: "Try demo mode" }));
  expect(commands).toHaveBeenCalledWith("start_demo", expect.anything());
  await act(() => emit("deck-changed", demo));
  expect(screen.getAllByRole("article")).toHaveLength(9);
  expect(screen.getByText("Demo data")).toBeInTheDocument();
});

it("shows a deck that was already there when the window opened", async () => {
  fakeCore(demo);
  render(<App />);
  expect(await screen.findAllByRole("article")).toHaveLength(9);
});

it("closing a card tells Rust which one", async () => {
  const commands = fakeCore(demo);
  render(<App />);
  const title = "Pick retry behavior for the API client";
  fireEvent.click(
    await screen.findByRole("button", { name: `Remove card: ${title}` }),
  );
  expect(commands).toHaveBeenCalledWith("close_session", { id: "demo-3" });
});

it("says so when Rust sends something it cannot read", async () => {
  const log = vi.spyOn(console, "error").mockImplementation(() => {});
  fakeCore({ isDemo: false, sessions: [{ id: "broken" }] });
  render(<App />);
  expect(await screen.findByRole("alert")).toHaveTextContent("out of date");
  expect(log).toHaveBeenCalled();
});

it("shows every problem", async () => {
  const problems = ["Sessions cannot be shown.", "Cards cannot be saved."];
  fakeCore({ ...empty, problems });
  render(<App />);
  const shown = await screen.findAllByRole("alert");
  expect(shown.map((alert) => alert.textContent)).toEqual(problems);
});

it("leaves demo mode", async () => {
  const commands = fakeCore(demo);
  render(<App />);
  fireEvent.click(await screen.findByRole("button", { name: "Leave demo" }));
  expect(commands).toHaveBeenCalledWith("leave_demo", expect.anything());
});

it("goes to the card of a clicked alert", async () => {
  Element.prototype.scrollIntoView = vi.fn();
  fakeCore({ ...demo, isDemo: false });
  render(<App />);
  const cards = await screen.findAllByRole("listitem");
  const card = cards.find((item) => item.dataset.id === "demo-3");
  fireEvent.click(screen.getByRole("button", { name: "My work" }));
  await act(() => emit("show-card", "demo-3"));
  expect(card).toHaveFocus();
  expect(screen.getByRole("button", { name: "My work" })).toHaveAttribute(
    "aria-expanded",
    "false",
  );
});

it("offers alerts, but not during the demo", async () => {
  fakeCore(empty);
  render(<App />);
  const name = "Turn on alerts";
  expect(await screen.findByRole("button", { name })).toBeInTheDocument();
  await act(() => emit("deck-changed", demo));
  expect(screen.queryByRole("button", { name })).not.toBeInTheDocument();
});
