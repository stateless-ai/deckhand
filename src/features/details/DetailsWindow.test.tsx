import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import type { Entry, Opened, Page, Update } from "../../lib/details";
import { DetailsWindow } from "./DetailsWindow";

const bridge = vi.hoisted(() => ({
  update: (_: Update) => {},
  loadOlder: vi.fn<(before: number) => Promise<Page>>(),
  loadStep: vi.fn<(id: number) => Promise<Opened>>(),
}));

vi.mock("../../lib/details", () => ({
  loadOlder: bridge.loadOlder,
  loadStep: bridge.loadStep,
  watchDetails: (onUpdate: (update: Update) => void) => {
    bridge.update = onUpdate;
    return () => {};
  },
}));

const head: Update["head"] = {
  session: "11111111-2222-3333-4444-555555555555",
  tool: "claude",
  place: null,
  model: "opus",
  title: "Fix the login",
  path: "/code/shop",
  branch: "fix-login",
  status: "working",
  reason: null,
  needsYouSince: null,
  hasEnded: false,
};

function tell(entries: Entry[], more: Partial<Update> = {}) {
  act(() =>
    bridge.update({
      head,
      edition: 1,
      entries,
      hasGaps: false,
      problem: null,
      ...more,
    }),
  );
}

const nothing: Opened = {
  input: null,
  output: null,
  files: [],
  moreFiles: 0,
  isCut: false,
};

/** jsdom does no layout, so this gives the conversation a height. */
function layOut(sizes: { scrollTop: number; scrollHeight: number }) {
  const box = screen.getByRole("region", { name: "Conversation" });
  Object.defineProperty(box, "clientHeight", { value: 500, writable: true });
  Object.defineProperty(box, "scrollHeight", {
    value: sizes.scrollHeight,
    writable: true,
  });
  box.scrollTop = sizes.scrollTop;
  return box;
}

beforeEach(() => {
  // Without a layout the page is always near the top, so it may ask at any time.
  bridge.loadOlder.mockReset().mockReturnValue(new Promise(() => {}));
  bridge.loadStep.mockReset();
  render(<DetailsWindow />);
});
afterEach(cleanup);

it("shows the session and its conversation", () => {
  tell([
    { id: 0, kind: "prompt", text: "Please <b>fix</b> it" },
    { id: 1, kind: "reply", text: "I **did** <img src=x onerror=alert(1)>" },
    { id: 2, kind: "note", text: "Interrupted" },
  ]);
  expect(
    screen.getByRole("heading", { name: "Fix the login" }),
  ).toBeInTheDocument();
  for (const text of ["/code/shop", "fix-login", head.session, "Working"]) {
    expect(screen.getByText(text)).toBeInTheDocument();
  }
  expect(screen.getByText("Please <b>fix</b> it")).toBeInTheDocument();
  expect(screen.getByText("did").tagName).toBe("STRONG");
  // What looks like HTML stays text.
  expect(document.querySelector("img")).toBeNull();
  expect(screen.getByText(/onerror=alert/)).toBeInTheDocument();
  expect(screen.getByText("Interrupted")).toBeInTheDocument();
});

it("says when there is nothing yet, gaps, problems and the end", () => {
  tell([]);
  expect(screen.getByText("Nothing asked yet")).toBeInTheDocument();
  tell([], { hasGaps: true, problem: "It cannot be read" });
  expect(
    screen.getByText("Some entries could not be shown"),
  ).toBeInTheDocument();
  expect(screen.getByRole("alert")).toHaveTextContent("It cannot be read");
  tell([], { head: { ...head, hasEnded: true } });
  expect(screen.getByRole("status")).toHaveTextContent(
    "This session has ended",
  );
  expect(screen.queryByText("Working")).not.toBeInTheDocument();
});

it("opens a step with its output and changes, and closes it again", async () => {
  bridge.loadStep.mockResolvedValue({
    ...nothing,
    input: "sed -i s/a/b/ x",
    output: "done",
    files: [
      {
        path: "/code/shop/x",
        hunks: [{ oldStart: 7, newStart: 7, lines: ["-a", "+b"] }],
      },
    ],
    moreFiles: 2,
    isCut: true,
  });
  tell([
    {
      id: 4,
      kind: "step",
      line: "Ran sed",
      state: "done",
      changes: [{ path: "/code/shop/x", added: 1, removed: 1 }],
    },
  ]);
  const step = screen.getByRole("button", { name: /Ran sed/ });
  expect(step).toHaveTextContent("+1 −1");
  expect(bridge.loadStep).not.toHaveBeenCalled();
  fireEvent.click(step);
  expect(await screen.findByText("done")).toBeInTheDocument();
  expect(bridge.loadStep).toHaveBeenCalledWith(4);
  for (const text of ["sed -i s/a/b/ x", "/code/shop/x", "a", "b"]) {
    expect(screen.getByText(text)).toBeInTheDocument();
  }
  expect(screen.getByText("2 more files changed")).toBeInTheDocument();
  expect(screen.getByText(/too long/)).toBeInTheDocument();
  fireEvent.click(step);
  expect(screen.queryByText("done")).not.toBeInTheDocument();
});

it("reads an open step again when its answer comes", async () => {
  const step = (state: "running" | "failed"): Entry => ({
    id: 0,
    kind: "step",
    line: "Ran sleep",
    state,
    changes: [],
  });
  bridge.loadStep.mockResolvedValueOnce(nothing);
  tell([step("running")]);
  const button = screen.getByRole("button", { name: /Ran sleep/ });
  expect(button).toHaveTextContent("Running");
  fireEvent.click(button);
  expect(await screen.findByText("No output yet")).toBeInTheDocument();
  bridge.loadStep.mockResolvedValueOnce({ ...nothing, output: "Too slow" });
  tell([step("failed")]);
  expect(await screen.findByText("Too slow")).toBeInTheDocument();
  expect(button).toHaveTextContent("Failed");
});

it("does not call a step running when the session stopped", () => {
  tell(
    [{ id: 0, kind: "step", line: "Ran x", state: "running", changes: [] }],
    { head: { ...head, status: "finished" } },
  );
  expect(screen.queryByText("Running")).not.toBeInTheDocument();
});

it("says why a step cannot be shown", async () => {
  bridge.loadStep.mockRejectedValue("This step cannot be shown");
  tell([{ id: 0, kind: "step", line: "Ran x", state: "done", changes: [] }]);
  fireEvent.click(screen.getByRole("button", { name: /Ran x/ }));
  expect(await screen.findByRole("alert")).toHaveTextContent(
    "This step cannot be shown",
  );
});

const reply = (id: number): Entry => ({ id, kind: "reply", text: `Nr ${id}` });

it("follows the end, but moves nobody who scrolled up", () => {
  tell([reply(0)]);
  const box = layOut({ scrollTop: 500, scrollHeight: 1000 });
  fireEvent.scroll(box);
  layOut({ scrollTop: 500, scrollHeight: 1200 });
  tell([reply(1)]);
  expect(box.scrollTop).toBe(1200);
  expect(screen.queryByRole("button", { name: /New activity/ })).toBeNull();

  layOut({ scrollTop: 100, scrollHeight: 1200 });
  fireEvent.scroll(box);
  layOut({ scrollTop: 100, scrollHeight: 1400 });
  tell([reply(2)]);
  expect(box.scrollTop).toBe(100);
  fireEvent.click(screen.getByRole("button", { name: /New activity/ }));
  expect(box.scrollTop).toBe(1400);
  fireEvent.scroll(box);
  expect(screen.queryByRole("button", { name: /New activity/ })).toBeNull();
});

it("loads older entries near the top and keeps the place", async () => {
  tell([reply(7), reply(8)]);
  const box = layOut({ scrollTop: 50, scrollHeight: 2000 });
  bridge.loadOlder.mockImplementation(async () => {
    await Promise.resolve();
    layOut({ scrollTop: 50, scrollHeight: 2300 });
    return { edition: 1, entries: [reply(6)] };
  });
  fireEvent.scroll(box);
  fireEvent.scroll(box);
  expect(await screen.findByText("Nr 6")).toBeInTheDocument();
  expect(bridge.loadOlder).toHaveBeenCalledTimes(1);
  expect(bridge.loadOlder).toHaveBeenCalledWith(7);
  expect(box.scrollTop).toBe(350);
});
