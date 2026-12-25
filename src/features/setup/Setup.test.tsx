import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { fakeSettings } from "../../test-data/settings";
import { Setup } from "./Setup";

beforeEach(() => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
});

afterEach(() => {
  cleanup();
  clearMocks();
  vi.useRealTimers();
});

function open(cards: string[] = [], waitsForCodex = false) {
  const core = fakeSettings();
  mockIPC(core.answer);
  const onFinish = vi.fn();
  const onTryDemo = vi.fn();
  const setup = (ids: string[], waits: boolean) => (
    <Setup
      cards={ids}
      waitsForCodex={waits}
      onTryDemo={onTryDemo}
      onStarted={() => {}}
      onFinish={onFinish}
    />
  );
  const { rerender } = render(setup(cards, waitsForCodex));
  return {
    core,
    onFinish,
    onTryDemo,
    show: (ids: string[]) => rerender(setup(ids, waitsForCodex)),
    codexWaits: (waits: boolean) => rerender(setup(cards, waits)),
  };
}

const click = (name: string) =>
  act(async () => fireEvent.click(screen.getByRole("button", { name })));
const title = () => screen.getByRole("heading", { level: 1 }).textContent;

it("leads through six pages and back", async () => {
  const { core, onTryDemo } = open();
  expect(title()).toMatch(/^Welcome to/);
  expect(screen.queryByRole("button", { name: "Back" })).toBeNull();
  await click("Try demo mode");
  expect(onTryDemo).toHaveBeenCalledOnce();

  await click("Next");
  expect(title()).toBe("Your agents");
  expect(screen.getByRole("heading", { level: 1 })).toHaveFocus();
  await act(async () =>
    fireEvent.click(await screen.findByRole("checkbox", { name: "Codex" })),
  );
  expect(core.of("change_setting")).toEqual([]);
  await click("Next");
  expect(core.of("change_setting")).toEqual([
    { key: "agents", value: ["claude", "claudeDesktop"] },
  ]);
  expect(title()).toBe("What is installed");
  expect(await screen.findByText("Version 2.1.358")).toBeInTheDocument();
  await click("Next");
  await click("Choose a folder");
  expect(await screen.findByText("/code")).toBeInTheDocument();
  await click("Next");
  await act(async () =>
    fireEvent.change(await screen.findByRole("combobox"), {
      target: { value: "terminal" },
    }),
  );
  expect(core.of("change_setting")[1]).toEqual({
    key: "terminal",
    value: "terminal",
  });
  expect(core.of("ask_for_alerts")).toHaveLength(0);
  await click("Next");
  expect(title()).toBe("Your first session");
  expect(core.of("ask_for_alerts")).toHaveLength(1);
  expect(screen.queryByRole("button", { name: "Next" })).toBeNull();
  await click("Back");
  expect(title()).toBe("Your terminal");
});

it("has a step for Codex, which stays after Codex was allowed", async () => {
  const { codexWaits } = open([], true);
  await click("Next");
  await click("Next");
  await click("Next");
  expect(title()).toBe("Allow Codex");
  expect(screen.getByText("Step 4 of 7")).toBeInTheDocument();
  expect(screen.getByRole("status")).toHaveTextContent("Waiting for Codex…");
  codexWaits(false);
  expect(title()).toBe("Allow Codex");
  expect(screen.getByRole("status")).toHaveTextContent("Codex is connected");
  await click("Next");
  expect(title()).toBe("Your repos");
  await click("Back");
  expect(title()).toBe("Allow Codex");
});

it("stays on its page when the step for Codex comes later", async () => {
  const { codexWaits } = open();
  await click("Next");
  await click("Next");
  await click("Next");
  expect(screen.getByText("Step 4 of 6")).toBeInTheDocument();
  codexWaits(true);
  expect(title()).toBe("Your repos");
  expect(screen.getByText("Step 5 of 7")).toBeInTheDocument();
  await click("Back");
  expect(title()).toBe("Allow Codex");
});

const next = () => screen.getByRole("button", { name: "Next" });
const box = (name: string | RegExp) => screen.findByRole("checkbox", { name });

it("installs what was picked and is missing, and tmux for the cards", async () => {
  const { core } = open();
  await click("Next");
  // Only what is there already is checked at first.
  expect(await box("Claude Code")).toBeChecked();
  const codex = await box("Codex desktop (not installed)");
  expect(codex).not.toBeChecked();
  await act(async () => fireEvent.click(codex));
  expect(core.of("install_tool")).toEqual([]);
  await click("Next");
  expect(title()).toBe("What is installed");
  await waitFor(() => expect(core.of("install_tool")).toHaveLength(2));
  const asked = core
    .of("install_tool")
    .map((args) => (args as { tool: string }).tool);
  expect(asked).toEqual(["codexDesktop", "tmux"]);
  await waitFor(() => expect(screen.queryByText("Missing")).toBeNull());
});

it("installs nothing that was not picked", async () => {
  const { core } = open();
  await click("Next");
  for (const name of ["Claude Code", "Codex"]) {
    fireEvent.click(await box(name));
  }
  await click("Next");
  expect(title()).toBe("What is installed");
  const button = await screen.findByRole("button", { name: "Install tmux" });
  expect(core.of("install_tool")).toEqual([]);
  await act(async () => fireEvent.click(button));
  await waitFor(() => expect(core.of("install_tool")).toHaveLength(1));
});

it("offers to install an agent that was not picked, and picks it then", async () => {
  const { core } = open();
  await click("Next");
  await box("Claude Code");
  await click("Next");
  const button = await screen.findByRole("button", {
    name: "Install Codex desktop",
  });
  const asked = () =>
    core.of("install_tool").map((args) => (args as { tool: string }).tool);
  await waitFor(() => expect(asked()).toEqual(["tmux"]));
  await act(async () => fireEvent.click(button));
  await waitFor(() => expect(asked()).toEqual(["tmux", "codexDesktop"]));
  expect(core.of("change_setting").at(-1)).toEqual({
    key: "agents",
    value: ["claude", "claudeDesktop", "codex", "codexDesktop"],
  });
  await waitFor(() => expect(screen.queryByText("Missing")).toBeNull());
  expect(screen.getByText("Codex desktop")).toBeInTheDocument();
});

it("says why something was not installed, and tries again", async () => {
  const { core } = open();
  core.refuse("install_tool", "No internet");
  await click("Next");
  await box("Claude Code");
  await click("Next");
  expect(await screen.findByRole("alert")).toHaveTextContent("No internet");
  core.refuse("install_tool", null);
  await click("Try again to install tmux");
  await waitFor(() => expect(screen.queryByRole("progressbar")).toBeNull());
  expect(screen.queryByRole("alert")).toBeNull();
  expect(screen.queryByRole("button", { name: /tmux/ })).toBeNull();
});

it("says so when something is not there after installing it", async () => {
  const { core } = open();
  core.loseInstalls();
  await click("Next");
  await box("Claude Code");
  await click("Next");
  expect(await screen.findByRole("alert")).toHaveTextContent("was not found");
});

it("does not go on before the choice is saved", async () => {
  const { core } = open();
  core.refuse("change_setting", "The file cannot be written");
  await click("Next");
  await box("Claude Code");
  await act(async () => fireEvent.click(next()));
  expect(title()).toBe("Your agents");
  expect(screen.getByRole("alert")).toHaveTextContent("cannot be written");
  expect(core.of("install_tool")).toEqual([]);
});

it("has no step for Codex when neither form of it is used", async () => {
  open([], true);
  await click("Next");
  const codex = await screen.findByRole("checkbox", { name: "Codex" });
  await act(async () => fireEvent.click(codex));
  await click("Next");
  await click("Next");
  expect(title()).toBe("Your repos");
});

it("can be skipped on every page", async () => {
  const { onFinish } = open();
  for (let page = 1; page <= 6; page += 1) {
    await click("Skip setup");
    expect(onFinish).toHaveBeenCalledTimes(page);
    if (page < 6) await click("Next");
  }
});

it("ends once when the first card arrives, but only on the last page", async () => {
  const { onFinish, show } = open();
  for (let page = 1; page < 6; page += 1) await click("Next");
  expect(screen.getByText("Waiting for the first card…")).toBeInTheDocument();
  await act(() => vi.advanceTimersByTimeAsync(60_000));
  expect(screen.getByText(/already open/)).toBeInTheDocument();
  show(["one"]);
  show(["one", "two"]);
  expect(onFinish).toHaveBeenCalledOnce();
});

it("does not run away when cards were there before", async () => {
  const { onFinish, show } = open();
  await click("Next");
  show(["one"]);
  expect(onFinish).not.toHaveBeenCalled();
  for (let page = 2; page < 6; page += 1) await click("Next");
  expect(screen.getByText(/first card is already/)).toBeInTheDocument();
  expect(onFinish).not.toHaveBeenCalled();
  await click("Show the cards");
  expect(onFinish).toHaveBeenCalledOnce();
});
