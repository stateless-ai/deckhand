import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import type { Session } from "../../../lib/session";
import { Card } from "./Card";

afterEach(cleanup);

function make(overrides: Partial<Session> = {}): Session {
  return {
    id: "s1",
    tool: "claude",
    model: "test-model",
    title: "A title",
    path: "/Users/me/project",
    branch: "dev",
    status: "working",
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
    ...overrides,
  };
}

it("shows tool, model, title, folder, branch, status, reason and message", () => {
  render(
    <Card
      session={make({
        status: "needs_you",
        needsYouSince: Date.now() - 60_000,
        reason: "Needs permission",
        message: "Do the thing",
      })}
      onClose={vi.fn()}
    />,
  );
  expect(screen.getByText("Claude Code")).toBeInTheDocument();
  expect(screen.getByText("test-model")).toBeInTheDocument();
  expect(screen.getByRole("heading", { name: "A title" })).toBeInTheDocument();
  expect(screen.getByText("project")).toBeInTheDocument();
  expect(screen.getByText("dev")).toBeInTheDocument();
  expect(screen.getByText("Needs you")).toBeInTheDocument();
  expect(screen.getByText("Needs permission")).toBeInTheDocument();
  expect(screen.getByText("Do the thing")).toBeInTheDocument();
});

it("says when a session runs in the desktop app", () => {
  const place = { kind: "claude", app: "Claude" } as const;
  render(<Card session={make({ place })} onClose={vi.fn()} />);
  expect(screen.getByText("Claude desktop")).toBeInTheDocument();
  expect(screen.queryByText("Claude Code")).toBeNull();
});

it("model null, branch null and message null leave no null text", () => {
  const { container } = render(
    <Card
      session={make({ model: null, branch: null, message: null })}
      onClose={vi.fn()}
    />,
  );
  expect(container.textContent).not.toContain("null");
});

it("starting with no message shows Nothing asked yet", () => {
  render(
    <Card
      session={make({ status: "starting", message: null })}
      onClose={vi.fn()}
    />,
  );
  expect(screen.getByText("Nothing asked yet")).toBeInTheDocument();
});

it("a message containing markup is shown as text and creates no img element", () => {
  const { container } = render(
    <Card session={make({ message: "<img src=x>" })} onClose={vi.fn()} />,
  );
  expect(screen.getByText("<img src=x>")).toBeInTheDocument();
  expect(container.querySelector("img")).toBeNull();
});

it("a session running in Deckhand shows its message as normal text", () => {
  render(
    <Card session={make({ message: "$ ls", agent: null })} onClose={vi.fn()} />,
  );
  expect(screen.getByText("$ ls")).toBeInTheDocument();
  expect(screen.queryByText("Terminal preview")).not.toBeInTheDocument();
});

it("the close button calls onClose once with the session id", () => {
  const onClose = vi.fn();
  render(<Card session={make()} onClose={onClose} />);
  fireEvent.click(screen.getByRole("button", { name: "Remove card: A title" }));
  expect(onClose).toHaveBeenCalledTimes(1);
  expect(onClose).toHaveBeenCalledWith("s1");
});

it("the title has the full path in its title attribute", () => {
  render(<Card session={make()} onClose={vi.fn()} />);
  expect(screen.getByRole("heading", { name: "A title" })).toHaveAttribute(
    "title",
    "/Users/me/project",
  );
});
