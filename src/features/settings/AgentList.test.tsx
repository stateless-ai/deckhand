import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { AgentList } from "./AgentList";

afterEach(cleanup);

const all = ["claude", "claudeDesktop", "codex", "codexDesktop"] as const;

const names = ["Claude Code", "Claude desktop", "Codex", "Codex desktop"];

it("shows all four boxes, in order, checked and enabled", () => {
  render(
    <AgentList
      chosen={all}
      isBusy={false}
      installed={all}
      onChange={vi.fn()}
    />,
  );
  const boxes = screen.queryAllByRole("checkbox");
  expect(boxes.map((box) => box.closest("li")?.textContent)).toEqual(names);
  for (const name of names) {
    const box = screen.getByRole("checkbox", { name });
    expect(box).toBeChecked();
    expect(box).toBeEnabled();
  }
});

it("disables the last checked box", () => {
  render(
    <AgentList
      chosen={["claudeDesktop"]}
      isBusy={false}
      installed={all}
      onChange={vi.fn()}
    />,
  );
  const claude = screen.getByRole("checkbox", { name: "Claude Code" });
  const claudeDesktop = screen.getByRole("checkbox", {
    name: "Claude desktop",
  });
  const codex = screen.getByRole("checkbox", { name: "Codex" });
  const codexDesktop = screen.getByRole("checkbox", {
    name: "Codex desktop",
  });
  expect(claudeDesktop).toBeChecked();
  expect(claudeDesktop).toBeDisabled();
  expect(claude).not.toBeChecked();
  expect(claude).toBeEnabled();
  expect(codex).not.toBeChecked();
  expect(codex).toBeEnabled();
  expect(codexDesktop).not.toBeChecked();
  expect(codexDesktop).toBeEnabled();
});

it("adds the checked agent in the fixed order", () => {
  const onChange = vi.fn();
  render(
    <AgentList
      chosen={["codexDesktop"]}
      isBusy={false}
      installed={all}
      onChange={onChange}
    />,
  );
  fireEvent.click(screen.getByRole("checkbox", { name: "Claude Code" }));
  expect(onChange).toHaveBeenCalledTimes(1);
  expect(onChange).toHaveBeenCalledWith(["claude", "codexDesktop"]);
});

it("keeps the rest in the fixed order when unchecking", () => {
  const onChange = vi.fn();
  render(
    <AgentList
      chosen={["codex", "claude"]}
      isBusy={false}
      installed={all}
      onChange={onChange}
    />,
  );
  fireEvent.click(screen.getByRole("checkbox", { name: "Codex" }));
  expect(onChange).toHaveBeenCalledTimes(1);
  expect(onChange).toHaveBeenCalledWith(["claude"]);
});

it("disables all four boxes while busy", () => {
  render(
    <AgentList chosen={all} isBusy={true} installed={all} onChange={vi.fn()} />,
  );
  for (const name of names) {
    expect(screen.getByRole("checkbox", { name })).toBeDisabled();
  }
});

it("marks the agents that are not on this Mac", () => {
  render(
    <AgentList
      chosen={all}
      isBusy={false}
      installed={["claude"]}
      onChange={vi.fn()}
    />,
  );
  const claude = screen.getByRole("checkbox", { name: "Claude Code" });
  const claudeDesktop = screen.getByRole("checkbox", {
    name: "Claude desktop (not installed)",
  });
  const codex = screen.getByRole("checkbox", {
    name: "Codex (not installed)",
  });
  const codexDesktop = screen.getByRole("checkbox", {
    name: "Codex desktop (not installed)",
  });
  expect(claude).toBeChecked();
  expect(claudeDesktop).toBeChecked();
  expect(codex).toBeChecked();
  expect(codexDesktop).toBeChecked();
});

it("still toggles an agent that is not installed", () => {
  const onChange = vi.fn();
  render(
    <AgentList
      chosen={["claude", "codex"]}
      isBusy={false}
      installed={["claude"]}
      onChange={onChange}
    />,
  );
  fireEvent.click(
    screen.getByRole("checkbox", { name: "Codex (not installed)" }),
  );
  expect(onChange).toHaveBeenCalledTimes(1);
  expect(onChange).toHaveBeenCalledWith(["claude"]);
});

it("adds no marker while the installed agents are looked for", () => {
  render(
    <AgentList
      chosen={all}
      isBusy={false}
      installed={null}
      onChange={vi.fn()}
    />,
  );
  const boxes = screen.queryAllByRole("checkbox");
  expect(boxes.map((box) => box.closest("li")?.textContent)).toEqual(names);
});
