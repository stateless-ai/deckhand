import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import {
  addRepoFolder,
  chooseFolder,
  cloneRepo,
  loadStartOptions,
  type StartOptions,
  startAgent,
  startInDesktop,
} from "../../lib/agents";
import { StartPanel } from "./StartPanel";

vi.mock("../../lib/agents", async (original) => ({
  ...(await original<typeof import("../../lib/agents")>()),
  loadStartOptions: vi.fn(),
  chooseFolder: vi.fn(),
  addRepoFolder: vi.fn(),
  cloneRepo: vi.fn(),
  startAgent: vi.fn(),
  startInDesktop: vi.fn(),
}));

const options: StartOptions = {
  tools: ["claude", "codex"],
  problem: null,
  desktops: ["claude"],
  terminals: ["claude", "codex"],
  places: [
    {
      folder: "~/code",
      problem: null,
      repos: [
        { name: "one", path: "/code/one" },
        { name: "two", path: "/code/two" },
      ],
    },
  ],
};

function show(onClose = () => {}) {
  const onStarted = vi.fn();
  render(<StartPanel onClose={onClose} onStarted={onStarted} />);
  return onStarted;
}

const press = (name: string) =>
  fireEvent.click(screen.getByRole("button", { name }));

beforeEach(() => {
  vi.mocked(loadStartOptions).mockReset().mockResolvedValue(options);
  vi.mocked(startAgent).mockReset().mockResolvedValue("abcd1234");
  vi.mocked(startInDesktop).mockReset().mockResolvedValue();
  vi.mocked(cloneRepo).mockReset().mockResolvedValue("/code/new");
  vi.mocked(chooseFolder).mockReset().mockResolvedValue(null);
  vi.mocked(addRepoFolder).mockReset().mockResolvedValue(true);
});
afterEach(cleanup);

it("starts the chosen agent in a repo with the prompt", async () => {
  const onStarted = show();
  fireEvent.click(await screen.findByRole("radio", { name: "Codex" }));
  const prompt = screen.getByRole("textbox", { name: "Prompt" });
  fireEvent.change(prompt, { target: { value: "Fix it" } });
  press("two");
  await waitFor(() => expect(onStarted).toHaveBeenCalledWith("abcd1234"));
  const start = { tool: "codex", folder: "/code/two", prompt: "Fix it" };
  expect(vi.mocked(startAgent).mock.calls).toEqual([[start]]);
});

it("starts once, however often it is clicked", async () => {
  vi.mocked(startAgent).mockReturnValue(new Promise(() => {}));
  show();
  fireEvent.click(await screen.findByRole("button", { name: "one" }));
  press("one");
  press("two");
  expect(startAgent).toHaveBeenCalledOnce();
  expect(screen.getByText("Starting…")).toBeInTheDocument();
});

it("keeps the prompt when starting fails", async () => {
  vi.mocked(startAgent).mockRejectedValue("tmux is not installed");
  const onStarted = show();
  const prompt = await screen.findByRole("textbox", { name: "Prompt" });
  fireEvent.change(prompt, { target: { value: "Fix it" } });
  press("one");
  expect(await screen.findByRole("alert")).toHaveTextContent(
    "tmux is not installed",
  );
  expect(prompt).toHaveValue("Fix it");
  expect(onStarted).not.toHaveBeenCalled();
});

it("clones a repo and starts in it", async () => {
  const onStarted = show();
  const field = await screen.findByRole("textbox", { name: "Repo to clone" });
  press("Clone and start");
  expect(cloneRepo).not.toHaveBeenCalled();
  fireEvent.change(field, { target: { value: "me/new" } });
  press("Clone and start");
  await waitFor(() => expect(onStarted).toHaveBeenCalled());
  expect(cloneRepo).toHaveBeenCalledWith("me/new");
  expect(vi.mocked(startAgent).mock.calls[0]?.[0].folder).toBe("/code/new");
});

it("starts in another folder, and does nothing when none is chosen", async () => {
  const onStarted = show();
  await screen.findByRole("button", { name: "one" });
  press("Start in other folder");
  await waitFor(() => expect(chooseFolder).toHaveBeenCalledOnce());
  expect(startAgent).not.toHaveBeenCalled();
  vi.mocked(chooseFolder).mockResolvedValue("/other");
  await waitFor(() => {
    press("Start in other folder");
    expect(chooseFolder).toHaveBeenCalledTimes(2);
  });
  await waitFor(() => expect(onStarted).toHaveBeenCalled());
  expect(vi.mocked(startAgent).mock.calls[0]?.[0].folder).toBe("/other");
});

it("asks for the repos folder the first time", async () => {
  vi.mocked(loadStartOptions).mockResolvedValueOnce({ ...options, places: [] });
  show();
  const choose = await screen.findByRole("button", {
    name: "Choose repos folder",
  });
  fireEvent.click(choose);
  expect(await screen.findByRole("button", { name: "one" })).toBeVisible();
});

it("says why nothing can be started", async () => {
  const problem = "tmux is not installed";
  vi.mocked(loadStartOptions).mockResolvedValue({ ...options, problem });
  show();
  expect(await screen.findByRole("alert")).toHaveTextContent(problem);
  expect(screen.queryByRole("textbox")).toBeNull();
});

it("shows no choice of agent when there is one", async () => {
  vi.mocked(loadStartOptions).mockResolvedValue({
    ...options,
    tools: ["claude"],
    desktops: [],
  });
  show();
  await screen.findByRole("button", { name: "one" });
  expect(screen.queryByRole("radio")).toBeNull();
});

it("starts in Claude desktop with the prompt, and closes", async () => {
  const onClose = vi.fn();
  const onStarted = show(onClose);
  fireEvent.click(
    await screen.findByRole("radio", { name: "In Claude desktop" }),
  );
  const prompt = screen.getByRole("textbox", { name: "Prompt" });
  fireEvent.change(prompt, { target: { value: "Fix it" } });
  press("one");
  await waitFor(() => expect(onClose).toHaveBeenCalledOnce());
  expect(startInDesktop).toHaveBeenCalledWith({
    tool: "claude",
    folder: "/code/one",
    prompt: "Fix it",
  });
  expect(startAgent).not.toHaveBeenCalled();
  expect(onStarted).not.toHaveBeenCalled();
});

it("runs Codex in Deckhand, whatever was chosen for Claude Code", async () => {
  const onStarted = show();
  fireEvent.click(
    await screen.findByRole("radio", { name: "In Claude desktop" }),
  );
  fireEvent.click(screen.getByRole("radio", { name: "Codex" }));
  expect(screen.queryByRole("radio", { name: "In Claude desktop" })).toBeNull();
  press("one");
  await waitFor(() => expect(onStarted).toHaveBeenCalled());
  expect(startInDesktop).not.toHaveBeenCalled();
});

it("starts Codex in its own app when that is there", async () => {
  const desktops = ["claude", "codex"] as const;
  vi.mocked(loadStartOptions).mockResolvedValue({
    ...options,
    desktops: [...desktops],
  });
  show();
  fireEvent.click(await screen.findByRole("radio", { name: "Codex" }));
  fireEvent.click(screen.getByRole("radio", { name: "In Codex desktop" }));
  press("one");
  const sent = { tool: "codex", folder: "/code/one", prompt: "" };
  await waitFor(() => expect(startInDesktop).toHaveBeenCalledWith(sent));
  expect(startAgent).not.toHaveBeenCalled();
});

it("only offers the desktop app when the terminal one is not used", async () => {
  vi.mocked(loadStartOptions).mockResolvedValue({
    ...options,
    tools: ["claude"],
    terminals: [],
  });
  show();
  expect(await screen.findByText("In Claude desktop")).toBeInTheDocument();
  expect(screen.queryByRole("radio", { name: "In Deckhand" })).toBeNull();
  press("one");
  const sent = { tool: "claude", folder: "/code/one", prompt: "" };
  await waitFor(() => expect(startInDesktop).toHaveBeenCalledWith(sent));
  expect(startAgent).not.toHaveBeenCalled();
});

it("does not offer Claude desktop when it is not installed", async () => {
  const without = { ...options, desktops: [] };
  vi.mocked(loadStartOptions).mockResolvedValue(without);
  show();
  await screen.findByRole("button", { name: "one" });
  expect(screen.queryByRole("radio", { name: "In Claude desktop" })).toBeNull();
});
