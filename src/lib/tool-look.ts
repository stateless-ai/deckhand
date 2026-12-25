import type { Place, Tool } from "./session";
import type { AgentName } from "./settings";

export const toolLook: Record<Tool, { label: string; color: string }> = {
  claude: { label: "Claude Code", color: "text-claude" },
  codex: { label: "Codex", color: "text-codex" },
};

/** The four that can be used, in the order they are shown everywhere. */
export const agents: readonly {
  name: AgentName;
  label: string;
  tool: Tool;
  isDesktop: boolean;
}[] = [
  { name: "claude", label: "Claude Code", tool: "claude", isDesktop: false },
  {
    name: "claudeDesktop",
    label: "Claude desktop",
    tool: "claude",
    isDesktop: true,
  },
  { name: "codex", label: "Codex", tool: "codex", isDesktop: false },
  {
    name: "codexDesktop",
    label: "Codex desktop",
    tool: "codex",
    isDesktop: true,
  },
];

const desktops: Record<Tool, string> = {
  claude: "Claude desktop",
  codex: "Codex desktop",
};

/** What a session's agent is called, so its desktop app can be told apart. */
export function agentName(tool: Tool, place: Place | null): string {
  return place?.kind === tool ? desktops[tool] : toolLook[tool].label;
}

/** These agents and one more, in the usual order. */
export function withAgent(
  chosen: readonly AgentName[],
  name: AgentName,
): AgentName[] {
  return agents
    .map((agent) => agent.name)
    .filter((one) => one === name || chosen.includes(one));
}
