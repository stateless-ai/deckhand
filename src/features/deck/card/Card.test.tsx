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
    runsInDeckhand: false,
    subagents: [],
    pullRequest: null,
    issue: null,
    git: null,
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
  expect(screen.getByText("project · dev")).toBeInTheDocument();
  expect(screen.getByText("Needs you")).toBeInTheDocument();
  expect(screen.getByText("Needs permission")).toBeInTheDocument();
  expect(screen.getByText("Do the thing")).toBeInTheDocument();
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

it("runsInDeckhand shows Terminal preview, other sessions do not", () => {
  const first = render(
    <Card
      session={make({ message: "$ ls", runsInDeckhand: true })}
      onClose={vi.fn()}
    />,
  );
  expect(screen.getByText("Terminal preview")).toBeInTheDocument();
  first.unmount();
  render(<Card session={make({ message: "$ ls" })} onClose={vi.fn()} />);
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
