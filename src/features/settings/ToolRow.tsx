import { useEffect, useRef, useState } from "react";
import type { InstalledTool } from "../../lib/settings";

const labels: Record<InstalledTool["id"], { name: string; for: string }> = {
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

export type Installing = {
  step: "waiting" | "preparing" | "downloading" | "installing";
  megabytes: number | null;
};

const texts: Record<Installing["step"], string> = {
  waiting: "Waiting…",
  preparing: "Preparing…",
  downloading: "Downloading…",
  installing: "Installing…",
};

function textOf({ step, megabytes }: Installing): string {
  const isSized = step === "downloading" && megabytes !== null;
  return isSized ? `${texts[step]} ${megabytes} MB` : texts[step];
}

type CopyState = "Copy" | "Copied" | "Not copied";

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
  const [copy, setCopy] = useState<CopyState>("Copy");
  const timer = useRef<number | undefined>(undefined);
  const command = tool.command;
  // These are a matter of taste, so nothing is wrong without them.
  const isFine = tool.isFound && tool.note === null;
  const isOptional = !tool.isFound && optional.includes(tool.id);

  useEffect(() => () => window.clearTimeout(timer.current), []);

  const copyCommand = async (text: string) => {
    try {
      await navigator.clipboard.writeText(text);
      setCopy("Copied");
    } catch (error) {
      console.error(error);
      setCopy("Not copied");
    }
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => setCopy("Copy"), 2000);
  };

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
      {installing !== null ? (
        <>
          <p role="status" className="text-ink-soft text-small">
            {textOf(installing)}
          </p>
          <progress
            aria-label={`Installing ${name}`}
            className="h-1 w-full accent-finished"
          />
        </>
      ) : problem !== null ? (
        <>
          <p role="alert" className="break-words text-error text-small">
            {problem}
          </p>
          {onInstall !== null && (
            <button
              type="button"
              aria-label={`Try again to install ${name}`}
              className="self-start rounded-card border border-line px-2 py-1 text-small text-ink"
              onClick={() => onInstall()}
            >
              Try again
            </button>
          )}
        </>
      ) : onInstall !== null ? (
        <>
          {tool.note !== null && <p className="text-small">{tool.note}</p>}
          <button
            type="button"
            aria-label={`Install ${name}`}
            className="self-start rounded-card border border-line px-2 py-1 text-small text-ink"
            onClick={() => onInstall()}
          >
            Install
          </button>
        </>
      ) : (
        <>
          {tool.note !== null && <p className="text-small">{tool.note}</p>}
          {command !== null && (
            <div className="flex items-baseline gap-2">
              <code className="min-w-0 break-all rounded-card bg-raised px-2 py-1 font-mono text-small">
                {command}
              </code>
              <button
                type="button"
                aria-label={`Copy the command for ${name}`}
                className="shrink-0 rounded-card border border-line px-2 py-1 text-small text-ink"
                onClick={() => {
                  void copyCommand(command);
                }}
              >
                {copy}
              </button>
            </div>
          )}
        </>
      )}
    </li>
  );
}
