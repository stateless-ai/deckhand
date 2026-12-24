import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import {
  cloneRepo,
  loadStartForm,
  type StartForm as StartFormData,
  startItemInDesktop,
  startOnItem,
} from "../../lib/agents";
import type { WorkRow } from "../../lib/my-work";
import { StartForm } from "./StartForm";

vi.mock("../../lib/agents", async (original) => ({
  ...(await original<typeof import("../../lib/agents")>()),
  loadStartForm: vi.fn(),
  startOnItem: vi.fn(),
  startItemInDesktop: vi.fn(),
  cloneRepo: vi.fn(),
}));

const issue = {
  repo: "me/one",
  number: 7,
  title: "Broken",
  url: "https://github.com/me/one/issues/7",
  branch: null,
} as WorkRow;
const pull = { ...issue, branch: "fix-it" } as WorkRow;

const form: StartFormData = {
  tools: ["claude", "codex"],
  problem: null,
  desktops: ["claude"],
  terminals: ["claude", "codex"],
  folder: "/code/one",
  hasRepoFolder: true,
  branch: "issue-7-broken",
  prompt: "Do #7",
  conversations: [
    { tool: "claude", id: "c1", title: "Earlier", updatedAt: 1 },
    { tool: "codex", id: "c2", title: "Other", updatedAt: 1 },
  ],
};

function show(row: WorkRow, onCancel = () => {}) {
  const onStarted = vi.fn();
  render(<StartForm row={row} onCancel={onCancel} onStarted={onStarted} />);
  return onStarted;
}

const start = async () =>
  fireEvent.click(await screen.findByRole("button", { name: "Start" }));
const sent = () => vi.mocked(startOnItem).mock.calls[0]?.[1];

beforeEach(() => {
  vi.mocked(loadStartForm).mockReset().mockResolvedValue(form);
  vi.mocked(startOnItem).mockReset().mockResolvedValue("abcd1234");
  vi.mocked(startItemInDesktop).mockReset().mockResolvedValue();
  vi.mocked(cloneRepo).mockReset().mockResolvedValue("/code/one");
});
afterEach(cleanup);

it("starts a new conversation on an issue's branch", async () => {
  const onStarted = show(issue);
  const branch = await screen.findByRole("textbox", { name: "Branch" });
  expect(branch).toHaveValue("issue-7-broken");
  fireEvent.change(branch, { target: { value: "mine" } });
  await start();
  await waitFor(() => expect(onStarted).toHaveBeenCalledWith("abcd1234"));
  expect(sent()).toEqual({
    tool: "claude",
    branch: "mine",
    prompt: "Do #7",
    conversation: null,
  });
});

it("empties and restores the prompt with the checkbox", async () => {
  show(issue);
  const box = await screen.findByRole("checkbox", {
    name: "Implement this issue",
  });
  const prompt = screen.getByRole("textbox", { name: "Prompt" });
  expect(box).toBeChecked();
  fireEvent.click(box);
  expect(prompt).toHaveValue("");
  fireEvent.click(box);
  expect(prompt).toHaveValue("Do #7");
});

it("resumes an earlier conversation, only with Claude Code", async () => {
  show(pull);
  fireEvent.click(await screen.findByRole("radio", { name: /Earlier/ }));
  expect(screen.queryByRole("textbox")).toBeNull();
  fireEvent.click(screen.getByRole("radio", { name: "Codex" }));
  expect(screen.queryByRole("radio", { name: /Earlier/ })).toBeNull();
  fireEvent.click(screen.getByRole("radio", { name: "Claude Code" }));
  await start();
  await waitFor(() => expect(sent()?.conversation).toBe("c1"));
});

it("goes on with a conversation of the chosen tool", async () => {
  vi.mocked(loadStartForm).mockResolvedValue({
    ...form,
    tools: ["claude", "codex"],
  });
  show(pull);
  await screen.findByRole("radio", { name: /Earlier/ });
  expect(screen.queryByRole("radio", { name: /Other/ })).toBeNull();
  fireEvent.click(screen.getByRole("radio", { name: "Codex" }));
  expect(screen.queryByRole("radio", { name: /Earlier/ })).toBeNull();
  fireEvent.click(screen.getByRole("radio", { name: /Other/ }));
  await start();
  await waitFor(() =>
    expect(sent()).toMatchObject({ tool: "codex", conversation: "c2" }),
  );
});

it("clones the repo first when it is missing", async () => {
  vi.mocked(loadStartForm).mockResolvedValueOnce({ ...form, folder: null });
  show(pull);
  expect(await screen.findByText(/is not on this Mac/)).toBeVisible();
  fireEvent.click(screen.getByRole("button", { name: "Clone it" }));
  expect(await screen.findByRole("button", { name: "Start" })).toBeVisible();
  expect(cloneRepo).toHaveBeenCalledWith("me/one");
});

it("stays open with what went wrong", async () => {
  const problem = "Another agent is working in this folder";
  vi.mocked(startOnItem).mockRejectedValue(problem);
  const onStarted = show(pull);
  await start();
  expect(await screen.findByRole("alert")).toHaveTextContent(problem);
  expect(onStarted).not.toHaveBeenCalled();
});

it("starts a new conversation in Claude desktop, on the item's branch", async () => {
  const onCancel = vi.fn();
  const onStarted = show(pull, onCancel);
  fireEvent.click(await screen.findByRole("radio", { name: /Earlier/ }));
  fireEvent.click(screen.getByRole("radio", { name: "In Claude desktop" }));
  expect(screen.queryByRole("radio", { name: /Earlier/ })).toBeNull();
  await start();
  await waitFor(() => expect(onCancel).toHaveBeenCalledOnce());
  const sent = { tool: "claude", branch: "issue-7-broken", prompt: "Do #7" };
  expect(startItemInDesktop).toHaveBeenCalledWith(pull, sent);
  expect(startOnItem).not.toHaveBeenCalled();
  expect(onStarted).not.toHaveBeenCalled();
});
