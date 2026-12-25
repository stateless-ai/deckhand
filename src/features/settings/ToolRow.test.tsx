import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import type { InstalledTool } from "../../lib/settings";
import { ToolRow } from "./ToolRow";

afterEach(cleanup);

const tool = (over: Partial<InstalledTool>): InstalledTool => ({
  id: "git",
  isFound: true,
  about: null,
  note: null,
  command: null,
  canInstall: false,
  ...over,
});

function mockClipboard(writeText: (text: string) => Promise<void>) {
  Object.defineProperty(navigator, "clipboard", {
    value: { writeText },
    configurable: true,
  });
}

it("shows a found tool with its path and no button", () => {
  mockClipboard(vi.fn().mockResolvedValue(undefined));
  render(
    <ul>
      <ToolRow
        tool={tool({ id: "git", isFound: true, about: "/usr/bin/git" })}
      />
    </ul>,
  );
  expect(screen.getByText("git")).toBeTruthy();
  expect(screen.getByText("Installed")).toBeTruthy();
  expect(screen.getByText("/usr/bin/git")).toBeTruthy();
  expect(screen.queryByRole("button")).toBeNull();
});

it("shows a missing tool with its command and the button", () => {
  mockClipboard(vi.fn().mockResolvedValue(undefined));
  render(
    <ul>
      <ToolRow
        tool={tool({
          id: "tmux",
          isFound: false,
          command: "brew install tmux",
        })}
      />
    </ul>,
  );
  expect(screen.getByText("Missing")).toBeTruthy();
  expect(screen.getByText("brew install tmux")).toBeTruthy();
  expect(
    screen.getByRole("button", { name: "Copy the command for tmux" }),
  ).toBeTruthy();
});

it("copies the command and says Copied", async () => {
  const writeText = vi.fn().mockResolvedValue(undefined);
  mockClipboard(writeText);
  render(
    <ul>
      <ToolRow
        tool={tool({
          id: "tmux",
          isFound: false,
          command: "brew install tmux",
        })}
      />
    </ul>,
  );
  fireEvent.click(
    screen.getByRole("button", { name: "Copy the command for tmux" }),
  );
  expect(await screen.findByText("Copied")).toBeTruthy();
  expect(writeText).toHaveBeenCalledWith("brew install tmux");
});

it("says Not copied when copying is rejected", async () => {
  const writeText = vi.fn().mockRejectedValue(new Error("denied"));
  mockClipboard(writeText);
  const error = vi.spyOn(console, "error").mockImplementation(() => {});
  render(
    <ul>
      <ToolRow
        tool={tool({
          id: "tmux",
          isFound: false,
          command: "brew install tmux",
        })}
      />
    </ul>,
  );
  fireEvent.click(
    screen.getByRole("button", { name: "Copy the command for tmux" }),
  );
  expect(await screen.findByText("Not copied")).toBeTruthy();
  expect(error).toHaveBeenCalledWith(expect.anything());
  error.mockRestore();
});
