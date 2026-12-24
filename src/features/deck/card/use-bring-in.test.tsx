import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { bringIn, loadBringIn } from "../../../lib/bring-in";
import type { Session } from "../../../lib/session";
import { useBringIn } from "./use-bring-in";

vi.mock("../../../lib/bring-in", () => ({
  loadBringIn: vi.fn(),
  bringIn: vi.fn(),
}));

const session = {
  id: "s1",
  title: "Fix it",
  tool: "claude",
  status: "finished",
  agent: null,
  place: { kind: "terminal", app: "Ghostty" },
} as Session;

const onBroughtIn = vi.fn();
function Harness(props: { session: Session }) {
  const { button, notice } = useBringIn(props.session, onBroughtIn);
  return (
    <>
      {button}
      {notice}
    </>
  );
}
const show = (change: Partial<Session> = {}) =>
  render(<Harness session={{ ...session, ...change }} />);
const press = (name: string | RegExp) =>
  fireEvent.click(screen.getByRole("button", { name }));

beforeEach(() => {
  onBroughtIn.mockReset();
  vi.mocked(loadBringIn)
    .mockReset()
    .mockResolvedValue({ leftOut: [], asks: null });
  vi.mocked(bringIn).mockReset().mockResolvedValue("a1");
});
afterEach(cleanup);

it("is there for both tools in anything with a terminal", () => {
  for (const tool of ["claude", "codex"] as const) {
    for (const kind of ["terminal", "editor", "app"] as const) {
      show({ tool, place: { kind, app: "X" } });
      expect(screen.getByRole("button")).toHaveAccessibleName(
        "Bring into Deckhand: Fix it",
      );
      cleanup();
    }
  }
  const others: Partial<Session>[] = [
    { place: { kind: "claude", app: "Claude" } },
    { place: null },
    { tool: "codex", place: { kind: "codex", app: "Codex" } },
    { place: null, agent: { id: "a1", hasEnded: false, outside: null } },
  ];
  for (const other of others) {
    show(other);
    expect(screen.queryByRole("button")).toBeNull();
    cleanup();
  }
});

it("asks first, and moves nothing when the user cancels", async () => {
  show();
  press(/^Bring into/);
  const question = await screen.findByRole("status");
  expect(question).toHaveTextContent("Text you typed but did not send is lost");
  expect(question).not.toHaveTextContent(/Not taken along|macOS|go on after/);
  press("Cancel");
  expect(screen.queryByRole("status")).toBeNull();
  expect(bringIn).not.toHaveBeenCalled();
});

it("says what is lost, as the session is at that moment", async () => {
  vi.mocked(loadBringIn).mockResolvedValue({
    leftOut: ["--effort", "-d"],
    asks: "Ghostty",
  });
  const { rerender } = show({ status: "working" });
  press(/^Bring into/);
  const question = await screen.findByRole("status");
  expect(question).toHaveTextContent("Its current step stops");
  expect(question).toHaveTextContent("Not taken along: --effort, -d.");
  expect(question).toHaveTextContent("may control Ghostty");
  rerender(<Harness session={{ ...session, status: "needs_you" }} />);
  expect(question).toHaveTextContent("What it asks now goes away");
  expect(question).not.toHaveTextContent("Its current step stops");
});

it("says so when the options cannot be read", async () => {
  vi.mocked(loadBringIn).mockResolvedValue({ leftOut: null, asks: null });
  show();
  press(/^Bring into/);
  expect(await screen.findByRole("status")).toHaveTextContent(
    "Its options cannot be read",
  );
});

it("moves once, and tells who it is now although its card is gone", async () => {
  let finish = (_: string) => {};
  vi.mocked(bringIn).mockReturnValue(
    new Promise((resolve) => {
      finish = resolve;
    }),
  );
  const { unmount } = show();
  press(/^Bring into/);
  await screen.findByRole("status");
  press("Move");
  press("Moving…");
  press(/^Bring into/);
  expect(screen.queryByRole("button", { name: "Cancel" })).toBeNull();
  expect(vi.mocked(bringIn).mock.calls).toEqual([["s1"]]);
  expect(loadBringIn).toHaveBeenCalledTimes(1);
  unmount();
  finish("a1");
  await waitFor(() => expect(onBroughtIn).toHaveBeenCalledWith("a1"));
});

it("says why it did not work, before and after the question", async () => {
  vi.mocked(loadBringIn).mockRejectedValueOnce("Nothing was asked in it yet");
  show();
  press(/^Bring into/);
  expect(await screen.findByRole("alert")).toHaveTextContent("Nothing was");
  press("OK");
  expect(screen.queryByRole("alert")).toBeNull();

  vi.mocked(bringIn).mockRejectedValue("Claude Code did not quit");
  press(/^Bring into/);
  await screen.findByRole("status");
  press("Move");
  expect(await screen.findByRole("alert")).toHaveTextContent("did not quit");
  expect(onBroughtIn).not.toHaveBeenCalled();
});
