import type { InstalledTool } from "../../lib/settings";
import { type Installing, ToolHelp } from "./ToolHelp";

export const labels: Record<
  InstalledTool["id"],
  { name: string; for: string }
> = {
  claude: { name: "Claude Code", for: "The agent in a terminal or a card" },
  claudeDesktop: {
    name: "Claude desktop",
    for: "The desktop app. Its sessions get cards too",
  },
  tmux: { name: "tmux", for: "Keeps agents running when Deckhand is closed" },
  git: {
    name: "git",
    for: "Shows branches and work that is not saved yet",
  },
  gh: { name: "GitHub CLI", for: "Shows pull requests, issues and My work" },
  codex: { name: "Codex", for: "Another agent in a terminal or a card" },
  codexDesktop: {
    name: "Codex desktop",
    for: "The desktop app. Its sessions get cards too",
  },
};

const optional: InstalledTool["id"][] = [
  "claudeDesktop",
  "codex",
  "codexDesktop",
];

export function ToolRow({
  tool,
  installing = null,
  problem = null,
  onInstall = null,
}: {
  tool: InstalledTool;
  installing?: Installing | null;
  problem?: string | null;
  onInstall?: (() => void) | null;
}) {
  const { name, for: purpose } = labels[tool.id];
  // These are a matter of taste, so nothing is wrong without them.
  const isFine = tool.isFound && tool.note === null;
  const isOptional = !tool.isFound && optional.includes(tool.id);

  return (
    <li className="flex flex-col gap-1 border-line border-b py-2 last:border-b-0">
      <div className="flex items-baseline gap-2">
        <span
          aria-hidden="true"
          className={
            isFine
              ? "text-finished"
              : isOptional
                ? "text-ink-soft"
                : "text-needs-you"
          }
        >
          {isFine ? "✓" : isOptional ? "–" : "!"}
        </span>
        <span className="sr-only">
          {tool.isFound ? "Installed" : "Missing"}
        </span>
        <span className="font-semibold text-body">{name}</span>
        <span className="text-ink-soft text-small">{purpose}</span>
      </div>
      {tool.about !== null && (
        <p className="break-all text-ink-soft text-small">{tool.about}</p>
      )}
      <ToolHelp
        tool={tool}
        name={name}
        installing={installing}
        problem={problem}
        onInstall={onInstall}
      />
    </li>
  );
}
