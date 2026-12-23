import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, it } from "vitest";
import type { Subagent } from "../../../lib/session";
import { SubagentList } from "./SubagentList";

afterEach(cleanup);

function subagent(n: number, line: string | null = null): Subagent {
  return {
    id: `s${n}`,
    type: `type-${n}`,
    status: "working",
    line,
    updatedAt: 0,
  };
}

function list(count: number): Subagent[] {
  return Array.from({ length: count }, (_, i) => subagent(i + 1));
}

it("renders an empty container for an empty list", () => {
  const { container } = render(<SubagentList subagents={[]} />);
  expect(container).toBeEmptyDOMElement();
});

it("shows all 3 subagents with no button", () => {
  render(<SubagentList subagents={list(3)} />);
  expect(screen.getByText("type-1")).toBeInTheDocument();
  expect(screen.getByText("type-2")).toBeInTheDocument();
  expect(screen.getByText("type-3")).toBeInTheDocument();
  expect(screen.queryByRole("button")).not.toBeInTheDocument();
});

it("shows 3 of 4 with a button that says +1 more", () => {
  render(<SubagentList subagents={list(4)} />);
  expect(screen.getByText("type-3")).toBeInTheDocument();
  expect(screen.queryByText("type-4")).not.toBeInTheDocument();
  const button = screen.getByRole("button", { name: "+1 more" });
  expect(button).toHaveAttribute("aria-expanded", "false");
});

it("shows 3 of 8, then all 8, then 3 again", () => {
  render(<SubagentList subagents={list(8)} />);
  expect(screen.queryByText("type-8")).not.toBeInTheDocument();
  const button = screen.getByRole("button", { name: "+5 more" });
  fireEvent.click(button);
  expect(screen.getByText("type-8")).toBeInTheDocument();
  expect(button).toHaveAttribute("aria-expanded", "true");
  expect(button).toHaveTextContent("Show fewer");
  fireEvent.click(button);
  expect(screen.queryByText("type-8")).not.toBeInTheDocument();
  expect(button).toHaveTextContent("+5 more");
});

it("shows a line that looks like markup as plain text", () => {
  const sub = subagent(1, "<b>bold</b>");
  render(<SubagentList subagents={[sub]} />);
  const line = screen.getByText("<b>bold</b>");
  expect(line).toHaveAttribute("title", "<b>bold</b>");
});
