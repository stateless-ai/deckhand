import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  within,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import {
  loadPullRequest,
  loadWork,
  type Trouble,
  type Work,
  type WorkGroup,
  type WorkRow,
} from "../../lib/my-work";
import type { Session } from "../../lib/session";
import { demoSessions } from "../../test-data/sessions";
import { MyWork } from "./MyWork";
import { troubleText } from "./trouble";
import { clearLoaded } from "./WorkRow";

vi.mock("../../lib/my-work", async (original) => ({
  ...(await original<typeof import("../../lib/my-work")>()),
  loadWork: vi.fn(),
  loadPullRequest: vi.fn(),
}));

const noop = () => {};
const none: Work = { rows: [], more: false };

function pull(number: number, more: Partial<WorkRow> = {}): WorkRow {
  return {
    number,
    title: `Pull ${number}`,
    url: `https://github.com/me/r/pull/${number}`,
    repo: "me/r",
    branch: `branch-${number}`,
    isDraft: false,
    kind: null,
    labels: [],
    blocked: false,
    ...more,
  };
}

function issue(number: number, repo: string, more: Partial<WorkRow> = {}) {
  const url = `https://github.com/${repo}/issues/${number}`;
  return pull(number, {
    title: `Issue about ${number}`,
    url,
    repo,
    branch: null,
    ...more,
  });
}

/** What GitHub answers for each list: rows, a whole list or a trouble. */
function answer(lists: Partial<Record<WorkGroup, Work | WorkRow[] | Trouble>>) {
  vi.mocked(loadWork).mockImplementation(async (group) => {
    const list = lists[group] ?? none;
    if ("kind" in list) throw list;
    return Array.isArray(list) ? { rows: list, more: false } : list;
  });
}

function show(sessions: Session[] = [], onClose = noop, onGo = vi.fn()) {
  render(
    <MyWork
      sessions={sessions}
      onClose={onClose}
      onGoToAgent={onGo}
      onStarted={noop}
    />,
  );
}

const group = (name: string) => screen.findByRole("region", { name });

beforeEach(() => {
  clearLoaded();
  vi.mocked(loadWork).mockReset();
  vi.mocked(loadPullRequest).mockReset();
});
afterEach(cleanup);

it("shows three lists with their counts", async () => {
  answer({
    mine: [pull(1), pull(2, { isDraft: true })],
    reviews: { rows: [pull(3)], more: true },
  });
  show();
  expect(screen.getAllByText("Loading…")).toHaveLength(3);
  expect(await screen.findByText("Pull 1")).toBeInTheDocument();
  const mine = await group("My open pull requests");
  expect(within(mine).getByRole("heading")).toHaveTextContent(
    "My open pull requests2",
  );
  expect(within(mine).getByText("PR #2 draft")).toBeInTheDocument();
  expect(within(mine).getByText("branch-1")).toBeInTheDocument();
  const reviews = await group("Waiting for my review");
  expect(within(reviews).getByRole("heading")).toHaveTextContent("1+");
  expect(screen.getByText("No issues assigned to you")).toBeInTheDocument();
});

it("says when nothing is waiting", async () => {
  answer({});
  show();
  expect(await screen.findByText("No open pull requests")).toBeInTheDocument();
  expect(screen.getByText("No reviews waiting")).toBeInTheDocument();
});

it("shows the other lists when one fails", async () => {
  answer({ mine: [pull(1)], reviews: { kind: "offline" } });
  show();
  expect(await screen.findByText("Pull 1")).toBeInTheDocument();
  const reviews = await group("Waiting for my review");
  expect(reviews).toHaveTextContent("GitHub cannot be reached.");
  expect(reviews).not.toHaveTextContent("No reviews waiting");
});

it("keeps an old list and says how old it is", async () => {
  answer({ mine: [pull(1)] });
  show();
  await screen.findByText("Pull 1");
  answer({ mine: { kind: "limited" } });
  fireEvent.click(screen.getByRole("button", { name: "Refresh" }));
  expect(await screen.findByText(/asked too often/)).toBeInTheDocument();
  expect(screen.getByText("Pull 1")).toBeInTheDocument();
  expect(screen.getByText(/Showing the list from/)).toBeInTheDocument();
});

it.each([
  [{ kind: "signed_out" }, "gh auth login"],
  [{ kind: "missing" }, "brew install gh"],
] as const)("says once how to fix $kind", async (trouble, command) => {
  answer({ mine: trouble, reviews: trouble, issues: trouble });
  show();
  expect(await screen.findByText(command)).toBeInTheDocument();
  expect(screen.queryByText("My open pull requests")).not.toBeInTheDocument();
});

it("lists issues by repo, with their type or labels", async () => {
  answer({
    issues: [
      issue(1, "me/b", { labels: ["api", "bug"] }),
      issue(2, "me/a", { kind: "Task", labels: ["x"], blocked: true }),
      issue(3, "me/b"),
    ],
  });
  show();
  await screen.findByText("Issue about 1");
  const repos = screen.getAllByRole("heading", { level: 4 });
  expect(repos.map((repo) => repo.textContent)).toEqual(["me/b", "me/a"]);
  const first = await group("me/b");
  expect(first).toHaveTextContent("Issue about 3");
  expect(first).toHaveTextContent("api, bug");
  expect(await group("me/a")).toHaveTextContent(/Issue #2Task\s*Blocked/);
});

it("shows titles as plain text", async () => {
  answer({ mine: [pull(1, { title: "<b>bold</b>" })] });
  show();
  expect(await screen.findByText("<b>bold</b>")).toBeInTheDocument();
});

it("goes to the agent that already works on it", async () => {
  const [first, second, third] = demoSessions(Date.now());
  if (!first?.issue || !second?.pullRequest || !third) {
    throw new Error("the demo changed");
  }
  const row = pull(1);
  const task = issue(9, "me/r");
  answer({ mine: [row, pull(2)], issues: [task] });
  const onClose = vi.fn();
  const onGo = vi.fn();
  const sessions = [
    third,
    { ...second, pullRequest: { ...second.pullRequest, url: row.url } },
    { ...first, issue: { ...first.issue, url: task.url } },
  ];
  show(sessions, onClose, onGo);
  const buttons = await screen.findAllByRole("button", { name: "Go to agent" });
  expect(buttons).toHaveLength(2);
  for (const button of buttons) fireEvent.click(button);
  expect(onGo.mock.calls).toEqual([[second.id], [first.id]]);
  expect(onClose).toHaveBeenCalledTimes(2);
  const start = screen.getByRole("button", { name: "Start agent" });
  expect(start).toHaveAttribute("aria-expanded", "false");
});

it("refreshes every list", async () => {
  answer({});
  show();
  fireEvent.click(await screen.findByRole("button", { name: "Refresh" }));
  const asked = vi.mocked(loadWork).mock.calls.map(([name]) => name);
  const once = ["mine", "reviews", "issues"];
  expect(asked).toEqual([...once, ...once]);
  expect(await screen.findByText("Refresh")).toBeInTheDocument();
});

it("loads the details of a pull request once, when pointed at", async () => {
  const pr = demoSessions(Date.now())[1]?.pullRequest ?? null;
  vi.mocked(loadPullRequest).mockResolvedValue(pr);
  answer({ mine: [pull(7)] });
  show();
  const link = await screen.findByRole("link", { name: "PR #7" });
  expect(loadPullRequest).not.toHaveBeenCalled();
  for (const _ of [1, 2]) {
    fireEvent.pointerEnter(link);
    const details = await screen.findByRole("tooltip");
    expect(await within(details).findByText("Checks")).toBeInTheDocument();
    fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.queryByRole("tooltip")).not.toBeInTheDocument();
  }
  expect(vi.mocked(loadPullRequest).mock.calls).toEqual([["me/r", 7]]);
});

it("opens GitHub from the title and from the number, as on a card", async () => {
  const row = pull(7, { isDraft: true });
  const task = issue(9, "me/r");
  answer({ mine: [row], issues: [task] });
  show();
  const title = await screen.findByRole("link", { name: "Pull 7" });
  const link = (name: string) => screen.getByRole("link", { name });
  expect(title).toHaveAttribute("href", row.url);
  expect(link("PR #7 draft")).toHaveAttribute("href", row.url);
  expect(link("Issue #9")).toHaveAttribute("href", task.url);
  fireEvent.pointerEnter(link("Issue #9"));
  const details = await screen.findByRole("tooltip");
  expect(details).toHaveTextContent("Issue about 9");
});

it("shows no details on the title", async () => {
  answer({ mine: [pull(7)] });
  show();
  const title = await screen.findByRole("link", { name: "Pull 7" });
  vi.useFakeTimers();
  fireEvent.pointerEnter(title);
  act(() => vi.advanceTimersByTime(1000));
  vi.useRealTimers();
  expect(screen.queryByRole("tooltip")).not.toBeInTheDocument();
  expect(loadPullRequest).not.toHaveBeenCalled();
});

it("says why the details of a pull request are missing", async () => {
  vi.mocked(loadPullRequest)
    .mockRejectedValueOnce({ kind: "too_slow" })
    .mockResolvedValueOnce(null);
  answer({ mine: [pull(7)] });
  show();
  const link = await screen.findByRole("link", { name: "PR #7" });
  fireEvent.pointerEnter(link);
  expect(await screen.findByText(/took too long/)).toBeInTheDocument();
  fireEvent.keyDown(window, { key: "Escape" });
  fireEvent.pointerEnter(link);
  expect(await screen.findByText(/does not know/)).toBeInTheDocument();
});

it("names the reason when there is one", () => {
  const reason = "settings.json has a mistake in line 2, column 5";
  expect(troubleText({ kind: "settings", reason }).text).toContain(reason);
  expect(troubleText({ kind: "other", reason: "Bad Gateway" }).text).toBe(
    "GitHub did not answer: Bad Gateway",
  );
});
