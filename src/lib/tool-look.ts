import type { Place, Tool } from "./session";

export const toolLook: Record<Tool, { label: string; color: string }> = {
  claude: { label: "Claude Code", color: "text-claude" },
  codex: { label: "Codex", color: "text-codex" },
};

const desktops: Record<Tool, string> = {
  claude: "Claude desktop",
  codex: "Codex desktop",
};

/** What a session's agent is called, so its desktop app can be told apart. */
export function agentName(tool: Tool, place: Place | null): string {
  return place?.kind === tool ? desktops[tool] : toolLook[tool].label;
}
