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

const branches = () =>
  screen.getByRole("textbox", { name: "Names of branches" });

function type(field: HTMLElement, text: string) {
  fireEvent.focus(field);
  fireEvent.change(field, { target: { value: text } });
}

it("saves a choice at once and says so", async () => {
  const core = await open();
  fireEvent.click(screen.getByRole("radio", { name: "Dark" }));
  expect(core.of("change_setting")).toEqual([{ key: "theme", value: "dark" }]);
  expect(await screen.findByText("Saved")).toBeInTheDocument();
  expect(screen.getByRole("radio", { name: "Dark" })).toBeChecked();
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
  type(branches(), "a-<number>");
  await act(() => vi.advanceTimersByTimeAsync(300));
  type(branches(), "ab-<number>");
  await act(() => vi.advanceTimersByTimeAsync(600));
  expect(core.of("change_setting")).toEqual([]);
  await act(() => vi.advanceTimersByTimeAsync(300));
  expect(core.of("change_setting")).toEqual([
    { key: "issueBranch", value: "ab-<number>" },
  ]);
  // Leaving the field does not save it again.
  await act(async () => fireEvent.blur(branches()));
  expect(core.of("change_setting")).toHaveLength(1);
});

it("saves text at once when the field is left", async () => {
  const core = await open();
  const field = screen.getByRole("textbox", { name: "Leave out" });
  type(field, "acme\n\n me/old ");
  await act(async () => fireEvent.blur(field));
  expect(core.of("change_setting")).toEqual([
    { key: "hide", value: ["acme", "me/old"] },
  ]);
  expect(field).toHaveValue("acme\nme/old");
});

it("keeps what cannot be used in the field, with the reason", async () => {
  const core = await open();
  core.refuse("change_setting", "This needs <number> in it");
  type(branches(), "wrong");
  await act(async () => fireEvent.blur(branches()));
  expect(screen.getByText("This needs <number> in it")).toBeInTheDocument();
  expect(branches()).toHaveValue("wrong");
  expect(branches()).toBeInvalid();

  core.refuse("change_setting", null);
  type(branches(), "x<number>");
  await act(async () => fireEvent.blur(branches()));
  expect(branches()).toBeValid();
  expect(branches()).toHaveValue("x<number>");
  // It follows the file again.
  act(() => core.edit({ issueBranch: "y<number>" }));
  expect(branches()).toHaveValue("y<number>");
});

it("does not send minutes that are no number", async () => {
  const core = await open();
  const field = screen.getByRole("textbox", { name: /^Remind me/ });
  type(field, "soon");
  await act(async () => fireEvent.blur(field));
  expect(screen.getByText(/whole number of minutes/)).toBeInTheDocument();
  expect(core.of("change_setting")).toEqual([]);
  type(field, "15");
  await act(async () => fireEvent.blur(field));
  expect(core.of("change_setting")).toEqual([
    { key: "reminderMinutes", value: 15 },
  ]);
});

it("shows what is changed by hand, but not over what is being typed", async () => {
  const core = await open();
  act(() => core.edit({ columns: 2, issueBranch: "hand-<number>" }));
  expect(screen.getByRole("radio", { name: "2" })).toBeChecked();
  expect(branches()).toHaveValue("hand-<number>");
  type(branches(), "mine-<number>");
  act(() => core.edit({ issueBranch: "again-<number>" }));
  expect(branches()).toHaveValue("mine-<number>");
});

it("changes nothing while the file has a mistake", async () => {
  const core = await open();
  act(() => core.edit({}, "settings.json has a mistake in line 3, column 1"));
  expect(screen.getByRole("alert")).toHaveTextContent("line 3, column 1");
  expect(branches()).toBeDisabled();
  expect(screen.getByRole("radio", { name: "Dark" })).toBeDisabled();
  expect(
    screen.getByRole("button", { name: "Open the settings file" }),
  ).toBeEnabled();
  act(() => core.edit({}));
  expect(branches()).toBeEnabled();
});

it("adds and removes folders", async () => {
  const core = await open({ repoFolders: ["~/old"] });
  fireEvent.click(await screen.findByRole("button", { name: "Add a folder" }));
  expect(await screen.findByText("/code")).toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: "Remove ~/old" }));
  expect(core.of("remove_repo_folder")).toEqual([{ folder: "~/old" }]);
});

it("explains macOS's question before a terminal is tried", async () => {
  const core = await open({ terminal: "ghostty" });
  mockIPC((command, args) => {
    const answer = core.answer(command, args);
    if (command !== "try_terminal") return answer;
    const { mayAsk } = args as { mayAsk: boolean };
    return { asks: mayAsk ? null : "Ghostty" };
  });
  fireEvent.click(screen.getByRole("button", { name: "Open a test window" }));
  fireEvent.click(await screen.findByRole("button", { name: "Continue" }));
  expect(await screen.findByText(/should be open now/)).toBeInTheDocument();
  expect(core.of("try_terminal")).toEqual([
    { terminal: "ghostty", mayAsk: false },
    { terminal: "ghostty", mayAsk: true },
  ]);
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
  expect(
    screen.getByRole("button", { name: "Open a test window" }),
  ).toHaveAttribute("aria-disabled", "true");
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
