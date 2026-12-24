import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import type { Session, Status } from "../../lib/session";
import { EmptyState } from "./EmptyState";
import { Header } from "./Header";

afterEach(cleanup);

function session(status: Status, id: string): Session {
  return {
    id,
    tool: "claude",
    model: null,
    title: `Session ${id}`,
    path: `/Users/demo/code/${id}`,
    branch: null,
    status,
    reason: null,
    needsYouSince: null,
    message: null,
    agent: null,
    place: null,
    subagents: [],
    pullRequest: null,
    issue: null,
    git: null,
    githubAsOf: null,
    startedAt: 0,
    updatedAt: 0,
  };
}

const noop = () => {};

it("shows the counts for a mixed list", () => {
  render(
    <Header
      sessions={[
        session("working", "a"),
        session("working", "b"),
        session("needs_you", "c"),
        session("needs_you", "d"),
        session("finished", "e"),
      ]}
      isDemo={false}
      columns={3}
      onColumnsChange={noop}
      onLeaveDemo={noop}
      panel={null}
      onToggle={noop}
      onSettings={noop}
      startButton={null}
      workButton={null}
    />,
  );
  expect(screen.getByText("2 working")).toBeInTheDocument();
  expect(screen.getByText("2 need you")).toBeInTheDocument();
  expect(screen.getByText("1 finished")).toBeInTheDocument();
});

it("says “1 needs you” for exactly one, with zero for the rest", () => {
  render(
    <Header
      sessions={[session("needs_you", "a")]}
      isDemo={false}
      columns={3}
      onColumnsChange={noop}
      onLeaveDemo={noop}
      panel={null}
      onToggle={noop}
      onSettings={noop}
      startButton={null}
      workButton={null}
    />,
  );
  expect(screen.getByText("1 needs you")).toBeInTheDocument();
  expect(screen.getByText("0 working")).toBeInTheDocument();
  expect(screen.getByText("0 finished")).toBeInTheDocument();
});

it("shows zero counts for an empty list", () => {
  render(
    <Header
      sessions={[]}
      isDemo={false}
      columns={3}
      onColumnsChange={noop}
      onLeaveDemo={noop}
      panel={null}
      onToggle={noop}
      onSettings={noop}
      startButton={null}
      workButton={null}
    />,
  );
  expect(screen.getByText("0 working")).toBeInTheDocument();
  expect(screen.getByText("0 need you")).toBeInTheDocument();
  expect(screen.getByText("0 finished")).toBeInTheDocument();
});

it("labels the data as demo only when it is demo mode", () => {
  const { rerender } = render(
    <Header
      sessions={[]}
      isDemo
      columns={3}
      onColumnsChange={noop}
      onLeaveDemo={noop}
      panel={null}
      onToggle={noop}
      onSettings={noop}
      startButton={null}
      workButton={null}
    />,
  );
  expect(screen.getByText("Demo data")).toBeInTheDocument();
  rerender(
    <Header
      sessions={[]}
      isDemo={false}
      columns={3}
      onColumnsChange={noop}
      onLeaveDemo={noop}
      panel={null}
      onToggle={noop}
      onSettings={noop}
      startButton={null}
      workButton={null}
    />,
  );
  expect(screen.queryByText("Demo data")).not.toBeInTheDocument();
});

it("checks the current column count and reports a new choice", () => {
  const onColumnsChange = vi.fn();
  render(
    <Header
      sessions={[]}
      isDemo={false}
      columns={3}
      onColumnsChange={onColumnsChange}
      onLeaveDemo={noop}
      panel={null}
      onToggle={noop}
      onSettings={noop}
      startButton={null}
      workButton={null}
    />,
  );
  expect(screen.getByRole("radio", { name: "3" })).toBeChecked();
  fireEvent.click(screen.getByRole("radio", { name: "4" }));
  expect(onColumnsChange).toHaveBeenCalledWith(4);
});

it("opens Settings, also in the demo", () => {
  const onSettings = vi.fn();
  render(
    <Header
      sessions={[]}
      isDemo
      columns={3}
      onColumnsChange={noop}
      onLeaveDemo={noop}
      panel={null}
      onToggle={noop}
      onSettings={onSettings}
      startButton={null}
      workButton={null}
    />,
  );
  fireEvent.click(screen.getByRole("button", { name: "Settings" }));
  expect(onSettings).toHaveBeenCalledOnce();
});

it("opens New agent, but not in the demo", () => {
  const onToggle = vi.fn();
  const header = (isDemo: boolean) => (
    <Header
      sessions={[]}
      isDemo={isDemo}
      columns={3}
      onColumnsChange={noop}
      onLeaveDemo={noop}
      panel="start"
      onToggle={onToggle}
      onSettings={noop}
      startButton={null}
      workButton={null}
    />
  );
  const { rerender } = render(header(false));
  const button = screen.getByRole("button", { name: "New agent" });
  expect(button).toHaveAttribute("aria-expanded", "true");
  fireEvent.click(button);
  expect(onToggle.mock.calls).toEqual([["start"]]);
  rerender(header(true));
  const inDemo = screen.getByRole("button", { name: "New agent" });
  expect(inDemo).toHaveAttribute("aria-disabled", "true");
});

it("invites demo mode and starting an agent", () => {
  const onTryDemo = vi.fn();
  const onStart = vi.fn();
  render(<EmptyState onStart={onStart} onTryDemo={onTryDemo} />);
  expect(
    screen.getByRole("heading", { level: 2, name: "No sessions yet" }),
  ).toBeInTheDocument();
  expect(
    screen.getByText(
      "Claude Code and Codex sessions on this Mac will appear here as cards.",
    ),
  ).toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: "Try demo mode" }));
  expect(onTryDemo).toHaveBeenCalledOnce();
  fireEvent.click(screen.getByRole("button", { name: "Start an agent" }));
  expect(onStart).toHaveBeenCalledOnce();
});

it("offers to leave demo mode, only while it is on", () => {
  const onLeaveDemo = vi.fn();
  const header = (isDemo: boolean) => (
    <Header
      sessions={[]}
      isDemo={isDemo}
      columns={3}
      onColumnsChange={noop}
      onLeaveDemo={onLeaveDemo}
      panel={null}
      onToggle={noop}
      onSettings={noop}
      startButton={null}
      workButton={null}
    />
  );
  const { rerender } = render(header(true));
  fireEvent.click(screen.getByRole("button", { name: "Leave demo" }));
  expect(onLeaveDemo).toHaveBeenCalledOnce();
  rerender(header(false));
  expect(screen.queryByText("Leave demo")).not.toBeInTheDocument();
});

it("opens My work, but not in the demo", () => {
  const onToggleWork = vi.fn();
  const header = (isDemo: boolean) => (
    <Header
      sessions={[]}
      isDemo={isDemo}
      columns={3}
      onColumnsChange={noop}
      onLeaveDemo={noop}
      panel={null}
      onToggle={onToggleWork}
      onSettings={noop}
      startButton={null}
      workButton={null}
    />
  );
  const { rerender } = render(header(false));
  fireEvent.click(screen.getByRole("button", { name: "My work" }));
  expect(onToggleWork).toHaveBeenCalledTimes(1);
  rerender(header(true));
  const button = screen.getByRole("button", { name: "My work" });
  expect(button).toHaveAttribute("aria-disabled", "true");
  fireEvent.click(button);
  expect(onToggleWork).toHaveBeenCalledTimes(1);
});
