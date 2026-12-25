import { type AgentName, agentNameSchema } from "../../lib/settings";
import { button } from "./look";
import { ToolRow } from "./ToolRow";
import type { ToolsHere } from "./use-tools";

/** What Deckhand works with, and whether it is there. */
export function ToolList({
  agents,
  here,
}: {
  /** Those the user picked. */
  agents: readonly AgentName[];
  here: ToolsHere;
}) {
  const { state, problem, look, install } = here;
  const tools = state?.tools ?? null;
  const isLooking = state?.isLooking ?? problem === null;
  const installs = state?.installs;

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
              <ToolRow
                key={tool.id}
                tool={tool}
                installing={installs?.[tool.id]?.installing}
                problem={tool.isFound ? null : installs?.[tool.id]?.problem}
                onInstall={tool.canInstall ? () => install([tool.id]) : null}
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
            if (!isLooking) look();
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
