import { useCallback, useEffect, useRef, useState } from "react";
import { problemFrom } from "../../lib/agents";
import {
  type AgentName,
  agentNameSchema,
  type InstalledTool,
  loadTools,
} from "../../lib/settings";
import { button } from "./look";
import { ToolRow } from "./ToolRow";
import { useInstalls } from "./use-installs";

function isAgent(id: InstalledTool["id"]): id is AgentName {
  return agentNameSchema.options.some((name) => name === id);
}

/** What Deckhand works with, and whether it is there. */
export function ToolList({
  agents,
  toInstall,
  onPick,
}: {
  /** Those the user picked. */
  agents: readonly AgentName[];
  /** What the user asked for on the page before. It is installed by itself. */
  toInstall: readonly InstalledTool["id"][];
  /** The user installs an agent that was not picked before. */
  onPick: (name: AgentName) => void;
}) {
  const [tools, setTools] = useState<InstalledTool[] | null>(null);
  const [isLooking, setIsLooking] = useState(true);
  const [problem, setProblem] = useState<string | null>(null);
  const last = useRef(0);

  const look = useCallback(async () => {
    last.current += 1;
    const mine = last.current;
    setIsLooking(true);
    setProblem(null);
    try {
      const found = await loadTools();
      if (mine === last.current) {
        setTools(found);
        setIsLooking(false);
      }
      return found;
    } catch (error) {
      if (mine === last.current) {
        setProblem(problemFrom(error));
        setIsLooking(false);
      }
      return null;
    }
  }, []);

  useEffect(() => {
    void look();
    return () => {
      last.current += 1;
    };
  }, [look]);

  const { states, install } = useInstalls(look);
  const hasBegun = useRef(false);
  useEffect(() => {
    if (tools === null || hasBegun.current) return;
    hasBegun.current = true;
    for (const { id, canInstall } of tools) {
      if (canInstall && toInstall.includes(id)) install(id);
    }
  }, [tools, toInstall, install]);

  return (
    <div className="flex flex-col gap-2">
      {tools !== null && (
        <ul>
          {tools
            .filter(
              ({ id, isFound }) =>
                !isFound || !isAgent(id) || agents.includes(id),
            )
            .map((tool) => (
              <ToolRow
                key={tool.id}
                tool={tool}
                installing={states[tool.id]?.installing}
                problem={tool.isFound ? null : states[tool.id]?.problem}
                onInstall={
                  tool.canInstall
                    ? () => {
                        install(tool.id);
                        if (isAgent(tool.id) && !agents.includes(tool.id)) {
                          onPick(tool.id);
                        }
                      }
                    : null
                }
              />
            ))}
        </ul>
      )}
      {problem !== null && (
        <p role="alert" className="text-error text-small">
          {problem}
        </p>
      )}
      <div className="flex items-baseline gap-2">
        <button
          type="button"
          aria-disabled={isLooking}
          onClick={() => {
            if (!isLooking) void look();
          }}
          className={button}
        >
          Check again
        </button>
        <span role="status" className="text-ink-soft text-small">
          {isLooking && "Looking…"}
        </span>
      </div>
    </div>
  );
}
