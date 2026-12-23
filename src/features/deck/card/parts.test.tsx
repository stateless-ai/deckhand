import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { openLink } from "../../../lib/open-link";
import type { Issue, PullRequest } from "../../../lib/session";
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
    <Chips branch={null} pullRequest={null} issue={null} git={null} />,
  );
  expect(container).toBeEmptyDOMElement();
  rerender(<Chips branch={null} pullRequest={null} issue={null} git={clean} />);
  expect(container).toBeEmptyDOMElement();
});

it("shows the branch, with its full name on hover", () => {
  render(<Chips pullRequest={null} branch="dev" issue={null} git={null} />);
  expect(screen.getByText("dev")).toHaveAttribute("title", "dev");
});

const pr: PullRequest = {
  number: 7,
  title: "Add search",
  url: "https://example.com/repo/pull/7",
  state: "open",
  branch: "search",
  target: "main",
  checks: { passed: 1, total: 2, failing: ["lint"] },
  review: "changes_requested",
  bots: [{ name: "review-bot", verdict: "Looks good", olderCommit: true }],
  sync: "behind",
  comments: 3,
  additions: 10,
  deletions: 4,
  files: 1,
};

const issue: Issue = {
  number: 42,
  title: "Rate limit the <b>API</b>",
  url: "https://example.com/repo/issues/42",
  labels: ["api"],
  status: "In progress",
  statusSince: null,
  assignee: "sam",
  otherAssignees: 2,
  blocked: true,
};

it.each([
  ["open", "PR #7"],
  ["draft", "PR #7 draft"],
  ["merged", "PR #7 merged"],
  ["closed", "PR #7 closed"],
] as const)("a pull request that is %s says %s", (state, label) => {
  render(
    <Chips
      branch={null}
      pullRequest={{ ...pr, state }}
      issue={null}
      git={null}
    />,
  );
  expect(screen.getByRole("link", { name: label })).toHaveAttribute(
    "href",
    pr.url,
  );
});

it("shows pull request details on hover, and closes them on Escape", async () => {
  render(<Chips branch={null} pullRequest={pr} issue={null} git={null} />);
  fireEvent.pointerEnter(screen.getByRole("link"));
  const details = await screen.findByRole("tooltip");
  for (const text of [
    "Add search",
    "search → main",
    "1 failing: lint",
    "Changes requested",
    "Behind the target branch",
    "(older commit)",
  ]) {
    expect(details).toHaveTextContent(text);
  }
  fireEvent.keyDown(window, { key: "Escape" });
  expect(screen.queryByRole("tooltip")).not.toBeInTheDocument();
});

it("stays open while the pointer is on the details", async () => {
  render(<Chips branch={null} pullRequest={pr} issue={null} git={null} />);
  fireEvent.pointerEnter(screen.getByRole("link"));
  const details = await screen.findByRole("tooltip");
  fireEvent.pointerLeave(screen.getByRole("link"));
  fireEvent.pointerEnter(details);
  await new Promise((resolve) => setTimeout(resolve, 250));
  expect(details).toBeInTheDocument();
  fireEvent.pointerLeave(details);
  await waitFor(() => expect(details).not.toBeInTheDocument());
});

it("shows issue details, with the title as plain text", async () => {
  render(<Chips branch={null} pullRequest={null} issue={issue} git={null} />);
  fireEvent.pointerEnter(screen.getByRole("link", { name: "Issue #42" }));
  const details = await screen.findByRole("tooltip");
  expect(details).toHaveTextContent(issue.title);
  expect(details).toHaveTextContent("sam and 2 more");
  expect(details).toHaveTextContent("Blocked");
});

it("a click opens the link in the browser", async () => {
  const open = vi.spyOn(window, "open").mockReturnValue(null);
  render(<Chips branch={null} pullRequest={pr} issue={null} git={null} />);
  fireEvent.click(screen.getByRole("link"));
  await waitFor(() => expect(open).toHaveBeenCalledOnce());
  expect(open.mock.calls[0]?.[0]).toBe(pr.url);
  open.mockRestore();
});

it("refuses links that are not https", async () => {
  await expect(openLink("javascript:alert(1)")).rejects.toThrow("https");
  await expect(openLink("file:///etc/hosts")).rejects.toThrow("https");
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
  render(<Chips branch={null} pullRequest={null} issue={null} git={git} />);
  expect(screen.getByText(label)).toBeInTheDocument();
});
