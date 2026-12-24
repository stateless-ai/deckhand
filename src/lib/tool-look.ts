import type { Tool } from "./session";

export const toolLook: Record<Tool, { label: string; color: string }> = {
  claude: { label: "Claude Code", color: "text-claude" },
  codex: { label: "Codex", color: "text-codex" },
};
