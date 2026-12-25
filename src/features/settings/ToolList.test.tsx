import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, it } from "vitest";
import type { AgentName } from "../../lib/settings";
import { ToolList } from "./ToolList";

afterEach(() => {
  cleanup();
  clearMocks();
});

const ids = [
  "claude",
  "claudeDesktop",
  "codex",
  "codexDesktop",
  "tmux",
  "git",
  "gh",
];

async function count(agents: AgentName[]) {
  mockIPC((command) =>
    command === "get_tools"
      ? ids.map((id) => ({
          id,
          isFound: true,
          about: `about ${id}`,
          note: null,
          command: null,
          canInstall: false,
        }))
      : null,
  );
  render(<ToolList agents={agents} toInstall={[]} onPick={() => {}} />);
  await screen.findByText("about git");
  return ids.filter((id) => screen.queryByText(`about ${id}`) !== null);
}

it("shows every tool when every agent is picked", async () => {
  const agents: AgentName[] = [
    "claude",
    "claudeDesktop",
    "codex",
    "codexDesktop",
  ];
  expect(await count(agents)).toEqual([
    "claude",
    "claudeDesktop",
    "codex",
    "codexDesktop",
    "tmux",
    "git",
    "gh",
  ]);
});

it("shows the picked agent, and the tools around it", async () => {
  expect(await count(["codex"])).toEqual(["codex", "tmux", "git", "gh"]);
});

it("shows the picked desktop agent, and the tools around it", async () => {
  expect(await count(["claudeDesktop"])).toEqual([
    "claudeDesktop",
    "tmux",
    "git",
    "gh",
  ]);
});

it("shows only the tools around it when no agent is picked", async () => {
  expect(await count([])).toEqual(["tmux", "git", "gh"]);
});
