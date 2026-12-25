import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { fakeSettings } from "../../test-data/settings";
import { SettingsWindow } from "./SettingsWindow";

beforeEach(() => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
});

afterEach(() => {
  cleanup();
  clearMocks();
  vi.useRealTimers();
});

async function open(over: Parameters<typeof fakeSettings>[0] = {}) {
  const core = fakeSettings(over);
  mockIPC(core.answer);
  render(<SettingsWindow />);
  await screen.findByRole("heading", { name: "Look" });
  return core;
}

const prompt = () =>
  screen.getByRole("textbox", { name: "Default issue prompt" });

function type(field: HTMLElement, text: string) {
  fireEvent.focus(field);
  fireEvent.change(field, { target: { value: text } });
}

it("has the terminal first, and no list of what is installed", async () => {
  await open();
  const titles = screen.getAllByRole("heading", { level: 2 });
  expect(titles.map((title) => title.textContent)).toEqual([
    "Terminal",
    "Agents you use",
    "Repo folders",
    "GitHub orgs",
    "Prompts",
    "Files",
    "Look",
  ]);
});

it("saves a choice at once and says so", async () => {
  const core = await open();
  fireEvent.click(screen.getByRole("radio", { name: "Dark" }));
  expect(core.of("change_setting")).toEqual([{ key: "theme", value: "dark" }]);
  expect(await screen.findByText("Saved")).toBeInTheDocument();
  expect(screen.getByRole("radio", { name: "Dark" })).toBeChecked();
});

const installCodex = "Install Codex desktop";

it("installs a missing agent that is not checked, and checks it", async () => {
  const core = await open({ agents: ["claude"] });
  const install = await screen.findByRole("button", { name: installCodex });
  expect(core.of("install_tool")).toEqual([]);
  expect(
    screen.getByRole("checkbox", { name: "Codex desktop (not installed)" }),
  ).not.toBeChecked();
  fireEvent.click(install);
  expect(core.of("change_setting")).toEqual([
    { key: "agents", value: ["claude", "codexDesktop"] },
  ]);
  act(() => core.edit({ agents: ["claude", "codexDesktop"] }));
  expect(
    await screen.findByRole("checkbox", { name: "Codex desktop" }),
  ).toBeChecked();
  expect(core.of("install_tool")).toMatchObject([{ tool: "codexDesktop" }]);
  expect(screen.queryByRole("button", { name: installCodex })).toBeNull();
});

it("says why an agent was not installed, and tries again", async () => {
  const core = await open({ agents: ["codexDesktop"] });
  core.refuse("install_tool", "No internet");
  fireEvent.click(await screen.findByRole("button", { name: installCodex }));
  expect(await screen.findByRole("alert")).toHaveTextContent("No internet");
  core.refuse("install_tool", null);
  fireEvent.click(
    screen.getByRole("button", { name: "Try again to install Codex desktop" }),
  );
  expect(
    await screen.findByRole("checkbox", { name: "Codex desktop" }),
  ).toBeInTheDocument();
});

it("saves which agents are in use, or says why not", async () => {
  const core = await open();
  const codex = () => screen.getByRole("checkbox", { name: "Codex" });
  await act(async () => fireEvent.click(codex()));
  expect(core.of("change_setting")).toEqual([
    { key: "agents", value: ["claude", "claudeDesktop", "codexDesktop"] },
  ]);
  expect(codex()).not.toBeChecked();
  expect(
    await screen.findByRole("checkbox", {
      name: "Codex desktop (not installed)",
    }),
  ).toBeChecked();
  core.refuse("change_setting", "The disk is full");
  await act(async () => fireEvent.click(codex()));
  expect(screen.getByText("The disk is full")).toBeInTheDocument();
  expect(codex()).not.toBeChecked();
});

it("adds and removes orgs, or says why not", async () => {
  const core = await open({ githubOrgs: ["acme"] });
  const add = async (org: string) => {
    fireEvent.change(screen.getByRole("textbox", { name: "GitHub org" }), {
      target: { value: org },
    });
    await act(async () =>
      fireEvent.click(screen.getByRole("button", { name: "Add" })),
    );
  };
  await add("tide");
  await act(async () =>
    fireEvent.click(screen.getByRole("button", { name: "Remove acme" })),
  );
  expect(core.of("change_setting")).toEqual([
    { key: "githubOrgs", value: ["acme", "tide"] },
    { key: "githubOrgs", value: ["tide"] },
  ]);
  core.refuse("change_setting", "This can only have names");
  await add("a b");
  expect(screen.getByText("This can only have names")).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Remove a b" })).toBeNull();
});

it("saves the app that opens files, or says why not", async () => {
  const core = await open();
  await screen.findByRole("option", { name: "Two" });
  const select = screen.getByRole("combobox", { name: "Open files with" });
  await act(async () =>
    fireEvent.change(select, { target: { value: "b.two" } }),
  );
  core.edit({ openFilesWith: "b.two" });
  await vi.waitFor(() => expect(select).toHaveDisplayValue("Two"));
  await act(async () => fireEvent.change(select, { target: { value: "" } }));
  expect(core.of("change_setting")).toEqual([
    { key: "openFilesWith", value: "b.two" },
    { key: "openFilesWith", value: null },
  ]);
  core.refuse("change_setting", "The disk is full");
  await act(async () =>
    fireEvent.change(select, { target: { value: "a.one" } }),
  );
  expect(screen.getByText("The disk is full")).toBeInTheDocument();
});

it("goes back when a choice was not saved", async () => {
  const core = await open();
  core.refuse("change_setting", "The disk is full");
  fireEvent.click(screen.getByRole("radio", { name: "2" }));
  expect(await screen.findByText("The disk is full")).toBeInTheDocument();
  expect(screen.getByRole("radio", { name: "4" })).toBeChecked();
});

it("saves text after a pause, not with each letter", async () => {
  const core = await open();
  type(prompt(), "a");
  await act(() => vi.advanceTimersByTimeAsync(300));
  type(prompt(), "ab");
  await act(() => vi.advanceTimersByTimeAsync(600));
  expect(core.of("change_setting")).toEqual([]);
  await act(() => vi.advanceTimersByTimeAsync(300));
  expect(core.of("change_setting")).toEqual([
    { key: "issuePrompt", value: "ab" },
  ]);
  // Leaving the field does not save it again.
  await act(async () => fireEvent.blur(prompt()));
  expect(core.of("change_setting")).toHaveLength(1);
});

it("saves text at once when the field is left", async () => {
  const core = await open();
  type(prompt(), "acme");
  await act(async () => fireEvent.blur(prompt()));
  expect(core.of("change_setting")).toEqual([
    { key: "issuePrompt", value: "acme" },
  ]);
  expect(prompt()).toHaveValue("acme");
});

it("keeps what cannot be used in the field, with the reason", async () => {
  const core = await open();
  core.refuse("change_setting", "This is no name");
  type(prompt(), "wrong");
  await act(async () => fireEvent.blur(prompt()));
  expect(screen.getByText("This is no name")).toBeInTheDocument();
  expect(prompt()).toHaveValue("wrong");
  expect(prompt()).toBeInvalid();

  core.refuse("change_setting", null);
  type(prompt(), "x");
  await act(async () => fireEvent.blur(prompt()));
  expect(prompt()).toBeValid();
  expect(prompt()).toHaveValue("x");
  // It follows the file again.
  act(() => core.edit({ issuePrompt: "y" }));
  expect(prompt()).toHaveValue("y");
});

it("shows what is changed by hand, but not over what is being typed", async () => {
  const core = await open();
  act(() => core.edit({ columns: 2, issuePrompt: "hand" }));
  expect(screen.getByRole("radio", { name: "2" })).toBeChecked();
  expect(prompt()).toHaveValue("hand");
  type(prompt(), "mine");
  act(() => core.edit({ issuePrompt: "again" }));
  expect(prompt()).toHaveValue("mine");
});

it("changes nothing while the file has a mistake", async () => {
  const core = await open();
  act(() => core.edit({}, "settings.json has a mistake in line 3, column 1"));
  expect(screen.getByRole("alert")).toHaveTextContent("line 3, column 1");
  expect(prompt()).toBeDisabled();
  expect(screen.getByRole("radio", { name: "Dark" })).toBeDisabled();
  expect(
    screen.getByRole("button", { name: "Open the settings file" }),
  ).toBeEnabled();
  act(() => core.edit({}));
  expect(prompt()).toBeEnabled();
});

it("adds and removes folders", async () => {
  const core = await open({ repoFolders: ["~/old"] });
  fireEvent.click(await screen.findByRole("button", { name: "Add a folder" }));
  expect(await screen.findByText("/code")).toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: "Remove ~/old" }));
  expect(core.of("remove_repo_folder")).toEqual([{ folder: "~/old" }]);
});

const terminals = () =>
  screen.getByRole("combobox", { name: "Agents open in" });

it("lists the terminals, and which one is missing", async () => {
  const core = await open();
  expect(terminals()).toHaveDisplayValue("Choose a terminal");
  expect(
    await screen.findByRole("option", { name: "iTerm (not installed)" }),
  ).toBeDisabled();
  expect(screen.queryByLabelText("Custom command")).toBeNull();
  await act(async () =>
    fireEvent.change(terminals(), { target: { value: "terminal" } }),
  );
  expect(core.of("change_setting")).toEqual([
    { key: "terminal", value: "terminal" },
  ]);
  expect(terminals()).toHaveDisplayValue("Terminal");
});

it("asks for the command of another terminal before it is chosen", async () => {
  const core = await open({ terminal: "ghostty" });
  fireEvent.change(terminals(), { target: { value: "custom" } });
  expect(core.of("change_setting")).toEqual([]);
  const field = screen.getByRole("textbox", { name: "Custom command" });
  type(field, "kitty {command}");
  await act(async () => fireEvent.blur(field));
  expect(core.of("change_setting")).toEqual([
    { key: "terminalCommand", value: "kitty {command}" },
    { key: "terminal", value: "custom" },
  ]);
  expect(terminals()).toHaveDisplayValue("Custom command");
  // The command stays for later when another one is chosen.
  await act(async () =>
    fireEvent.change(terminals(), { target: { value: "ghostty" } }),
  );
  expect(screen.queryByRole("textbox", { name: "Custom command" })).toBeNull();
  await act(async () =>
    fireEvent.change(terminals(), { target: { value: "custom" } }),
  );
  expect(core.of("change_setting").slice(2)).toEqual([
    { key: "terminal", value: "ghostty" },
    { key: "terminal", value: "custom" },
  ]);
});
