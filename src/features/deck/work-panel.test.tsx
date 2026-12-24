import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { loadWork, type WorkRow } from "../../lib/my-work";
import type { PullRequest } from "../../lib/session";
import { demoSessions } from "../../test-data/sessions";
import { Deck } from "./Deck";

vi.mock("../../lib/my-work", async (original) => ({
  ...(await original<typeof import("../../lib/my-work")>()),
  loadWork: vi.fn(),
  loadPullRequest: vi.fn(),
}));

const noop = () => {};
const url = "https://github.com/me/r/pull/12";
const sessions = demoSessions(Date.now()).map((session) =>
  session.pullRequest === null || session.id !== "demo-2"
    ? session
    : {
        ...session,
        pullRequest: { ...session.pullRequest, url } satisfies PullRequest,
      },
);
const row: WorkRow = {
  number: 12,
  title: "Add search",
  url,
  repo: "me/r",
  branch: "search",
  isDraft: false,
  kind: null,
  labels: [],
  blocked: false,
};

beforeEach(() => {
  Element.prototype.scrollIntoView = vi.fn();
  vi.mocked(loadWork).mockImplementation(async (group) => ({
    rows: group === "mine" ? [row] : [],
    more: false,
  }));
});
afterEach(cleanup);

function open() {
  render(
    <Deck
      columns={4}
      onColumnsChange={() => {}}
      onSettings={() => {}}
      sessions={sessions}
      isDemo={false}
      onClose={noop}
      onTryDemo={noop}
      onLeaveDemo={noop}
    />,
  );
  const button = screen.getByRole("button", { name: "My work" });
  expect(loadWork).not.toHaveBeenCalled();
  fireEvent.click(button);
  expect(button).toHaveAttribute("aria-expanded", "true");
  return button;
}

const panel = () => screen.queryByRole("region", { name: "My work" });

afterEach(() => vi.mocked(loadWork).mockReset());

it("opens and closes with the button, Escape and a click elsewhere", () => {
  const button = open();
  expect(panel()).toBeInTheDocument();
  fireEvent.click(button);
  expect(panel()).not.toBeInTheDocument();

  fireEvent.click(button);
  fireEvent.keyDown(panel() ?? button, { key: "Escape" });
  expect(panel()).not.toBeInTheDocument();
  expect(button).toHaveFocus();

  fireEvent.click(button);
  fireEvent.pointerDown(panel() ?? button);
  expect(panel()).toBeInTheDocument();
  fireEvent.pointerDown(document.body);
  expect(panel()).not.toBeInTheDocument();
});

it("goes to the card of the agent that works on it", async () => {
  open();
  fireEvent.click(await screen.findByRole("button", { name: "Go to agent" }));
  expect(panel()).not.toBeInTheDocument();
  const card = document.querySelector('[data-id="demo-2"]');
  expect(card).toHaveFocus();
  expect(card?.scrollIntoView).toHaveBeenCalled();
});
