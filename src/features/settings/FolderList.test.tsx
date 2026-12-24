import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import type { RepoFolder } from "../../lib/settings";
import { FolderList } from "./FolderList";

afterEach(cleanup);

const folder = (overrides: Partial<RepoFolder> = {}): RepoFolder => ({
  folder: "~/code",
  count: 0,
  problem: null,
  ...overrides,
});

it("asks which folder and offers one", () => {
  const onAdd = vi.fn();
  render(
    <FolderList folders={[]} isBusy={false} onAdd={onAdd} onRemove={vi.fn()} />,
  );
  expect(screen.getByText("Which folder holds your repos?")).toBeTruthy();
  expect(screen.getByRole("button", { name: "Choose a folder" })).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Choose a folder" }));
  expect(onAdd).toHaveBeenCalledTimes(1);
});

it("shows the counts of the folders", () => {
  render(
    <FolderList
      folders={[
        folder({ folder: "~/code", count: 0 }),
        folder({ folder: "~/work", count: 1 }),
        folder({ folder: "~/stuff", count: 12 }),
      ]}
      isBusy={false}
      onAdd={vi.fn()}
      onRemove={vi.fn()}
    />,
  );
  expect(screen.getByText("no repos")).toBeTruthy();
  expect(screen.getByText("1 repo")).toBeTruthy();
  expect(screen.getByText("12 repos")).toBeTruthy();
  expect(screen.getByRole("button", { name: "Add a folder" })).toBeTruthy();
});

it("shows a problem in place of the count", () => {
  render(
    <FolderList
      folders={[
        folder({ folder: "~/code", count: 3, problem: "It is not there" }),
      ]}
      isBusy={false}
      onAdd={vi.fn()}
      onRemove={vi.fn()}
    />,
  );
  expect(screen.getByText("It is not there")).toBeTruthy();
  expect(screen.queryByText("3 repos")).toBeNull();
});

it("removes the folder its button names", () => {
  const onRemove = vi.fn();
  render(
    <FolderList
      folders={[folder({ folder: "~/code" })]}
      isBusy={false}
      onAdd={vi.fn()}
      onRemove={onRemove}
    />,
  );
  fireEvent.click(screen.getByRole("button", { name: "Remove ~/code" }));
  expect(onRemove).toHaveBeenCalledWith("~/code");
});

it("lets nothing happen while it is busy", () => {
  const onAdd = vi.fn();
  const onRemove = vi.fn();
  render(
    <FolderList
      folders={[folder({ folder: "~/code" })]}
      isBusy
      onAdd={onAdd}
      onRemove={onRemove}
    />,
  );
  fireEvent.click(screen.getByRole("button", { name: "Remove ~/code" }));
  fireEvent.click(screen.getByRole("button", { name: "Add a folder" }));
  expect(onRemove).not.toHaveBeenCalled();
  expect(onAdd).not.toHaveBeenCalled();
});
