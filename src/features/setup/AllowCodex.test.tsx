import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, it } from "vitest";
import { AllowCodex } from "./AllowCodex";

afterEach(cleanup);

it("shows the three steps in order", () => {
  render(<AllowCodex isWaiting />);
  const steps = screen.getAllByRole("listitem").map((step) => step.textContent);
  expect(steps).toEqual([
    "Start codex in a terminal",
    "Choose “Trust all and continue”",
    "Send it any message",
  ]);
});

it("waits for Codex while it is waiting", () => {
  render(<AllowCodex isWaiting />);
  expect(screen.getByRole("status").textContent).toBe("Waiting for Codex…");
});

it("announces that Codex is connected, in the same element", () => {
  const { rerender } = render(<AllowCodex isWaiting />);
  const waiting = screen.getByRole("status");

  rerender(<AllowCodex isWaiting={false} />);
  expect(screen.getByRole("status")).toBe(waiting);
  expect(screen.getByRole("status").textContent).toBe("✓ Codex is connected");
});
