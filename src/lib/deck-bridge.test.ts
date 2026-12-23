import { expect, it } from "vitest";
import sent from "../../fixtures/demo-deck.json";
import { deckSchema } from "./deck-bridge";
import { statusSchema } from "./session";

it("accepts the deck as Rust sends it, with nothing left out", () => {
  expect(deckSchema.parse(sent)).toEqual(sent);
});

it("the demo opens with every status", () => {
  const statuses = new Set(sent.sessions.map(({ status }) => status));
  expect([...statuses].sort()).toEqual([...statusSchema.options].sort());
});
