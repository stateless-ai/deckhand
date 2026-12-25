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

/** What Deckhand works with, and whether it is there. */
export function ToolList({ agents }: { agents: readonly AgentName[] }) {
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
      if (mine === last.current) setTools(found);
    } catch (error) {
      if (mine === last.current) setProblem(problemFrom(error));
    }
    if (mine === last.current) setIsLooking(false);
  }, []);

  useEffect(() => {
    void look();
    return () => {
      last.current += 1;
    };
  }, [look]);

  return (
    <div className="flex flex-col gap-2">
      {tools !== null && (
        <ul>
          {tools
            .filter((tool) => {
              const { id } = tool;
              return (
                !agentNameSchema.options.some((name) => name === id) ||
                agents.some((name) => name === id)
              );
            })
            .map((tool) => (
              <ToolRow key={tool.id} tool={tool} />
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
