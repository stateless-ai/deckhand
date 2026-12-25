import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import type { InstalledTool } from "../../lib/settings";
import type { Installing } from "./ToolHelp";
import { ToolRow } from "./ToolRow";

afterEach(cleanup);

const missing: InstalledTool = {
  id: "codexDesktop",
  isFound: false,
  about: null,
  note: "A note",
  command: "a command",
  canInstall: true,
};

const statuses: [Installing, string][] = [
  [{ step: "waiting", megabytes: null }, "Waiting…"],
  [{ step: "preparing", megabytes: null }, "Preparing…"],
  [{ step: "downloading", megabytes: null }, "Downloading…"],
  [{ step: "downloading", megabytes: 120 }, "Downloading… 120 MB"],
  [{ step: "installing", megabytes: null }, "Installing…"],
];

it.each(statuses)("%j shows %s", (installing, text) => {
  render(<ToolRow tool={missing} installing={installing} />);
  expect(screen.getByRole("status")).toHaveTextContent(text);
  expect(
    screen.getByRole("progressbar", { name: "Installing Codex desktop" }),
  ).toBeInTheDocument();
  expect(screen.queryByRole("button")).not.toBeInTheDocument();
  expect(screen.queryByText("A note")).not.toBeInTheDocument();
});

it("shows the Install button instead of the command", () => {
  const onInstall = vi.fn();
  render(<ToolRow tool={missing} onInstall={onInstall} />);
  const button = screen.getByRole("button", { name: "Install Codex desktop" });
  fireEvent.click(button);
  expect(onInstall).toHaveBeenCalledTimes(1);
  expect(screen.queryByText("a command")).not.toBeInTheDocument();
  expect(screen.getByText("A note")).toBeInTheDocument();
});

it("shows the problem and a Try again button", () => {
  const onInstall = vi.fn();
  render(<ToolRow tool={missing} problem="It broke" onInstall={onInstall} />);
  expect(screen.getByRole("alert")).toHaveTextContent("It broke");
  const button = screen.getByRole("button", {
    name: "Try again to install Codex desktop",
  });
  fireEvent.click(button);
  expect(onInstall).toHaveBeenCalledTimes(1);
});

it("shows the problem without a button when onInstall is null", () => {
  render(<ToolRow tool={missing} problem="It broke" />);
  expect(screen.getByRole("alert")).toHaveTextContent("It broke");
  expect(screen.queryByRole("button")).not.toBeInTheDocument();
});
