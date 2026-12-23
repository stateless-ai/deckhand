import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, it } from "vitest";
import { Chips } from "./Chips";
import { StatusBadge } from "./StatusBadge";

afterEach(cleanup);

it.each([
  ["starting", "Starting"],
  ["working", "Working"],
  ["needs_you", "Needs you"],
  ["finished", "Finished"],
  ["error", "Error"],
  ["quiet", "Quiet"],
  ["lost", "Lost"],
] as const)("status %s says %s", (status, word) => {
  render(<StatusBadge status={status} needsYouSince={null} />);
  expect(screen.getByText(word)).toBeInTheDocument();
});

it("shows how long it has waited only when it needs you", () => {
  const since = Date.now() - 12 * 60_000;
  const { rerender } = render(
    <StatusBadge status="needs_you" needsYouSince={since} />,
  );
  expect(screen.getByText("12m")).toBeInTheDocument();
  rerender(<StatusBadge status="working" needsYouSince={since} />);
  expect(screen.queryByText("12m")).not.toBeInTheDocument();
});

it("shows no chips when there is nothing to say", () => {
  const clean = { uncommittedFiles: 0, unpushedCommits: 0, neverPushed: false };
  const { container, rerender } = render(
    <Chips pullRequest={null} issue={null} git={null} />,
  );
  expect(container).toBeEmptyDOMElement();
  rerender(<Chips pullRequest={null} issue={null} git={clean} />);
  expect(container).toBeEmptyDOMElement();
});

it.each([
  ["open", "PR #7"],
  ["draft", "PR #7 draft"],
  ["merged", "PR #7 merged"],
  ["closed", "PR #7 closed"],
] as const)("a pull request that is %s says %s", (state, label) => {
  render(<Chips pullRequest={{ number: 7, state }} issue={null} git={null} />);
  expect(screen.getByText(label)).toBeInTheDocument();
});

it("shows the issue number, with its title on hover", () => {
  const issue = { number: 42, title: "Rate limit the API" };
  render(<Chips pullRequest={null} issue={issue} git={null} />);
  expect(screen.getByText("Issue #42")).toHaveAttribute("title", issue.title);
});

it.each([
  [4, 0, false, "4 uncommitted"],
  [0, 2, false, "2 unpushed"],
  [4, 2, false, "4 uncommitted, 2 unpushed"],
  [0, 2, true, "never pushed"],
  [1, 0, true, "1 uncommitted, never pushed"],
])("git warning %i, %i, %s says %s", (files, commits, never, label) => {
  const git = {
    uncommittedFiles: files,
    unpushedCommits: commits,
    neverPushed: never,
  };
  render(<Chips pullRequest={null} issue={null} git={git} />);
  expect(screen.getByText(label)).toBeInTheDocument();
});
