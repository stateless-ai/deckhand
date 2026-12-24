import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import type { FileApp } from "../../lib/settings";
import { EditorSelect } from "./EditorSelect";

afterEach(cleanup);

const apps: readonly FileApp[] = [
  { id: "a.one", name: "One" },
  { id: "b.two", name: "Two" },
];

it("offers the Mac's choice and the apps", () => {
  render(<EditorSelect apps={apps} value={null} onChange={vi.fn()} />);
  const select = screen.getByRole("combobox", { name: "Open files with" });
  expect(select).toHaveValue("");
  expect(select).toHaveDisplayValue("The Mac's choice");
  expect(screen.getAllByRole("option").map((o) => o.textContent)).toEqual([
    "The Mac's choice",
    "One",
    "Two",
  ]);
});

it("shows the chosen app", () => {
  render(<EditorSelect apps={apps} value="b.two" onChange={vi.fn()} />);
  const select = screen.getByRole("combobox", { name: "Open files with" });
  expect(select).toHaveValue("b.two");
  expect(select).toHaveDisplayValue("Two");
  expect(screen.getAllByRole("option")).toHaveLength(3);
});

it("marks a chosen app that is gone", () => {
  render(<EditorSelect apps={apps} value="c.old" onChange={vi.fn()} />);
  const select = screen.getByRole("combobox", { name: "Open files with" });
  expect(select).toHaveValue("c.old");
  expect(select).toHaveDisplayValue("c.old (not installed)");
  expect(screen.getAllByRole("option")).toHaveLength(4);
});

it("shows a bare id while the apps are looked for", () => {
  render(<EditorSelect apps={null} value="c.old" onChange={vi.fn()} />);
  const select = screen.getByRole("combobox", { name: "Open files with" });
  expect(select).toHaveValue("c.old");
  expect(select).toHaveDisplayValue("c.old");
  expect(screen.getAllByRole("option")).toHaveLength(2);
});

it("sends the chosen id", () => {
  const onChange = vi.fn();
  render(<EditorSelect apps={apps} value={null} onChange={onChange} />);
  fireEvent.change(screen.getByRole("combobox"), {
    target: { value: "a.one" },
  });
  expect(onChange).toHaveBeenCalledTimes(1);
  expect(onChange).toHaveBeenCalledWith("a.one");
});

it("sends null for the Mac's choice", () => {
  const onChange = vi.fn();
  render(<EditorSelect apps={apps} value="a.one" onChange={onChange} />);
  fireEvent.change(screen.getByRole("combobox"), {
    target: { value: "" },
  });
  expect(onChange).toHaveBeenCalledTimes(1);
  expect(onChange).toHaveBeenCalledWith(null);
});
