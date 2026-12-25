import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, it } from "vitest";
import type { AgentName } from "../../lib/settings";
import { ToolList } from "./ToolList";

afterEach(cleanup);

const ids = [
  "claude",
  "claudeDesktop",
  "codex",
  "codexDesktop",
  "tmux",
  "git",
  "gh",
] as const;

function count(agents: AgentName[]) {
  const tools = ids.map((id) => ({
    id,
    isFound: true,
    about: `about ${id}`,
    note: null,
    command: null,
    canInstall: false,
  }));
  const here = {
    state: { agents, tools, isLooking: false, installs: {} },
    problem: null,
    look: () => {},
    install: () => {},
  };
  render(<ToolList agents={agents} here={here} />);
  return ids.filter((id) => screen.queryByText(`about ${id}`) !== null);
}

it("shows every tool when every agent is picked", () => {
  const agents: AgentName[] = [
    "claude",
    "claudeDesktop",
    "codex",
    "codexDesktop",
  ];
  expect(count(agents)).toEqual([
    "claude",
    "claudeDesktop",
    "codex",
    "codexDesktop",
    "tmux",
    "git",
    "gh",
  ]);
});

it("shows the picked agent, and the tools around it", () => {
  expect(count(["codex"])).toEqual(["codex", "tmux", "git", "gh"]);
});

it("shows the picked desktop agent, and the tools around it", () => {
  expect(count(["claudeDesktop"])).toEqual([
    "claudeDesktop",
    "tmux",
    "git",
    "gh",
  ]);
});

it("shows only the tools around it when no agent is picked", () => {
  expect(count([])).toEqual(["tmux", "git", "gh"]);
});
