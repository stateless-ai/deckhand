import { expect, it } from "vitest";
import type { Place } from "../../../lib/session";
import { placeWords } from "./place-words";

const noPlace: Place | null = null;
const ghostty: Place = { kind: "terminal", app: "Ghostty" };
const zed: Place = { kind: "editor", app: "Zed" };
const claude: Place = { kind: "claude", app: "Claude" };
const app: Place = { kind: "app", app: "Figma" };

const rules = [
  {
    name: "agent with outside wins",
    input: {
      place: zed,
      isAgent: true,
      outside: "Ghostty",
      terminal: "Ghostty",
    },
    expected: "Go to terminal (Ghostty)",
  },
  {
    name: "agent with a chosen terminal",
    input: {
      place: ghostty,
      isAgent: true,
      outside: null,
      terminal: "Ghostty",
    },
    expected: "Pop out into Ghostty",
  },
  {
    name: "agent with nothing chosen",
    input: { place: null, isAgent: true, outside: null, terminal: null },
    expected: "Pop out",
  },
  {
    name: "no place is nowhere to go",
    input: { place: null, isAgent: false, outside: null, terminal: null },
    expected: null,
  },
  {
    name: "terminal place",
    input: { place: ghostty, isAgent: false, outside: null, terminal: null },
    expected: "Go to terminal (Ghostty)",
  },
  {
    name: "claude place",
    input: { place: claude, isAgent: false, outside: null, terminal: null },
    expected: "Open in Claude",
  },
  {
    name: "editor place",
    input: { place: zed, isAgent: false, outside: null, terminal: null },
    expected: "Go to Zed",
  },
  {
    name: "app place",
    input: { place: app, isAgent: false, outside: null, terminal: null },
    expected: "Go to Figma",
  },
] as const;

it.each(rules)("$name", ({ input, expected }) => {
  expect(placeWords(input)).toBe(expected);
});

it("an agent ignores place", () => {
  expect(
    placeWords({
      place: zed,
      isAgent: true,
      outside: null,
      terminal: "Ghostty",
    }),
  ).toBe("Pop out into Ghostty");
  expect(
    placeWords({ place: claude, isAgent: true, outside: null, terminal: null }),
  ).toBe("Pop out");
});

it("a session that is not an agent ignores outside and terminal", () => {
  expect(
    placeWords({
      place: zed,
      isAgent: false,
      outside: "Ghostty",
      terminal: "Ghostty",
    }),
  ).toBe("Go to Zed");
  expect(
    placeWords({
      place: noPlace,
      isAgent: false,
      outside: "Ghostty",
      terminal: "Ghostty",
    }),
  ).toBe(null);
});

it("opens a session of a desktop app there", () => {
  const go = (place: Place) =>
    placeWords({ place, isAgent: false, outside: null, terminal: null });
  expect(go(claude)).toBe("Open in Claude");
  expect(go({ kind: "codex", app: "Codex" })).toBe("Open in Codex");
});
