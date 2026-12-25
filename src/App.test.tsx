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

const empty: DeckState = {
  isDemo: false,
  sessions: [],
  problems: [],
  terminal: null,
  columns: 4,
  needsSetup: false,
  waitsForCodex: false,
};
const demo: DeckState = {
  isDemo: true,
  sessions: demoSessions(Date.now()),
  problems: [],
  terminal: null,
  columns: 4,
  needsSetup: false,
  waitsForCodex: false,
};

/** Stands in for the Rust side. Returns the commands it was sent. */
function fakeCore(deck: unknown) {
  const commands = vi.fn();
  mockIPC(
    (command, args) => {
      commands(command, args);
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

it("says what Codex waits for until it reports something", async () => {
  fakeCore({ ...empty, waitsForCodex: true });
  render(<App />);
  expect(await screen.findByText(/Trust all and continue/)).toBeTruthy();
  await act(() => emit("deck-changed", empty));
  expect(screen.queryByText(/Trust all and continue/)).toBeNull();
});

it("leaves Codex's question to the setup while that is open", async () => {
  fakeCore({ ...empty, waitsForCodex: true, needsSetup: true });
  render(<App />);
  expect(await screen.findByText("Step 1 of 7")).toBeInTheDocument();
  expect(screen.queryByText(/Trust all and continue/)).toBeNull();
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

it("shows the first steps in place of the cards, but not over the demo", async () => {
  const commands = fakeCore({ ...empty, needsSetup: true });
  render(<App />);
  await screen.findByRole("heading", { name: `Welcome to ${APP_NAME}` });
  expect(screen.queryByRole("button", { name: "My work" })).toBeNull();
  await act(() => emit("deck-changed", { ...demo, needsSetup: true }));
  expect(screen.getAllByRole("article")).toHaveLength(9);
  await act(() => emit("deck-changed", { ...empty, needsSetup: true }));
  fireEvent.click(screen.getByRole("button", { name: "Skip setup" }));
  expect(commands).toHaveBeenCalledWith("finish_setup", expect.anything());
  await act(() => emit("deck-changed", empty));
  expect(screen.getByText("No sessions yet")).toBeInTheDocument();
});

it("saves the columns, and says when that fails", async () => {
  const columns = vi.fn();
  mockIPC(
    (command, args) => {
      if (command === "get_deck") return empty;
      if (command !== "change_setting") return null;
      columns(args);
      return Promise.reject("The disk is full");
    },
    { shouldMockEvents: true },
  );
  render(<App />);
  fireEvent.click(await screen.findByRole("radio", { name: "2" }));
  expect(screen.getByRole("radio", { name: "2" })).toBeChecked();
  expect(await screen.findByRole("alert")).toHaveTextContent("disk is full");
  expect(columns).toHaveBeenCalledWith({ key: "columns", value: 2 });
  expect(screen.getByRole("radio", { name: "4" })).toBeChecked();
});

it("hands over a look from before the settings, once", async () => {
  localStorage.setItem("theme", "dark");
  const commands = fakeCore(empty);
  render(<App />);
  await vi.waitFor(() => expect(localStorage.getItem("theme")).toBeNull());
  expect(commands).toHaveBeenCalledWith("adopt_theme", { theme: "dark" });
});
