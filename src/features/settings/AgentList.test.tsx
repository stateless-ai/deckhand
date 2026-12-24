import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { AgentList } from "./AgentList";

afterEach(cleanup);

it("shows both checked and enabled", () => {
  render(
    <AgentList
      chosen={["claude", "codex"]}
      isBusy={false}
      onChange={vi.fn()}
    />,
  );
  const claude = screen.getByRole("checkbox", { name: "Claude Code" });
  const codex = screen.getByRole("checkbox", { name: "Codex" });
  expect(claude).toBeChecked();
  expect(claude).toBeEnabled();
  expect(codex).toBeChecked();
  expect(codex).toBeEnabled();
});

it("disables the last checked box", () => {
  render(<AgentList chosen={["claude"]} isBusy={false} onChange={vi.fn()} />);
  const claude = screen.getByRole("checkbox", { name: "Claude Code" });
  const codex = screen.getByRole("checkbox", { name: "Codex" });
  expect(claude).toBeChecked();
  expect(claude).toBeDisabled();
  expect(codex).not.toBeChecked();
  expect(codex).toBeEnabled();
});

it("adds the checked agent in the fixed order", () => {
  const onChange = vi.fn();
  render(<AgentList chosen={["codex"]} isBusy={false} onChange={onChange} />);
  fireEvent.click(screen.getByRole("checkbox", { name: "Claude Code" }));
  expect(onChange).toHaveBeenCalledTimes(1);
  expect(onChange).toHaveBeenCalledWith(["claude", "codex"]);
});

it("keeps the rest in the fixed order when unchecking", () => {
  const onChange = vi.fn();
  render(
    <AgentList
      chosen={["codex", "claude"]}
      isBusy={false}
      onChange={onChange}
    />,
  );
  fireEvent.click(screen.getByRole("checkbox", { name: "Codex" }));
  expect(onChange).toHaveBeenCalledTimes(1);
  expect(onChange).toHaveBeenCalledWith(["claude"]);
});

it("disables both boxes while busy", () => {
  render(
    <AgentList chosen={["claude", "codex"]} isBusy={true} onChange={vi.fn()} />,
  );
  const claude = screen.getByRole("checkbox", { name: "Claude Code" });
  const codex = screen.getByRole("checkbox", { name: "Codex" });
  expect(claude).toBeDisabled();
  expect(codex).toBeDisabled();
});
