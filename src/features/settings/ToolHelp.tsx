import { useEffect, useRef, useState } from "react";
import type { InstalledTool } from "../../lib/settings";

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

/** What to do about a tool that is missing, and how installing it goes. */
export function ToolHelp({
  tool,
  name,
  installing = null,
  problem = null,
  onInstall = null,
}: {
  tool: InstalledTool;
  name: string;
  installing?: Installing | null;
  problem?: string | null;
  onInstall?: (() => void) | null;
}) {
  const [copy, setCopy] = useState<CopyState>("Copy");
  const timer = useRef<number | undefined>(undefined);
  const command = tool.command;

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
    <>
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
    </>
  );
}
