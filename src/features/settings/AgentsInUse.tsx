import { useCallback, useEffect, useState } from "react";
import { problemFrom } from "../../lib/agents";
import {
  type AgentName,
  agentNameSchema,
  type InstalledTool,
  loadAgents,
  loadTools,
} from "../../lib/settings";
import { AgentList } from "./AgentList";
import { ToolHelp } from "./ToolHelp";
import { labels } from "./ToolRow";
import { useInstalls } from "./use-installs";
import { useSaving } from "./use-saving";

/** Which agents are offered, saved at once. One that is missing can be
 * installed. */
export function AgentsInUse({
  chosen,
  onSave,
}: {
  chosen: readonly AgentName[];
  onSave: (agents: AgentName[]) => Promise<void>;
}) {
  const [isBusy, setIsBusy] = useState(false);
  const [installed, setInstalled] = useState<AgentName[] | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const { save, said } = useSaving();
  useEffect(() => {
    let isGone = false;
    loadAgents().then(
      (found) => {
        if (!isGone) setInstalled(found);
      },
      (error: unknown) => {
        if (!isGone) setProblem(problemFrom(error));
      },
    );
    return () => {
      isGone = true;
    };
  }, []);
  const [tools, setTools] = useState<InstalledTool[] | null>(null);
  const look = useCallback(async () => {
    try {
      const found = await loadTools();
      setTools(found);
      setInstalled(
        agentNameSchema.options.filter((name) =>
          found.some((tool) => tool.id === name && tool.isFound),
        ),
      );
      return found;
    } catch (error) {
      setProblem(problemFrom(error));
      return null;
    }
  }, []);
  const { states, install } = useInstalls(look);
  const isMissing =
    installed !== null && chosen.some((name) => !installed.includes(name));
  useEffect(() => {
    if (isMissing) void look();
  }, [isMissing, look]);

  const help = (name: AgentName) => {
    const tool = tools?.find(({ id }) => id === name);
    if (tool === undefined) return null;
    const { canInstall } = tool;
    return (
      <ToolHelp
        // The user checked it, so there is no need to say what it is for.
        tool={canInstall ? { ...tool, note: null } : tool}
        name={labels[name].name}
        installing={states[name]?.installing}
        problem={states[name]?.problem}
        onInstall={canInstall ? () => install(name) : null}
      />
    );
  };

  return (
    <div className="flex flex-col gap-1">
      <AgentList
        chosen={chosen}
        installed={installed}
        isBusy={isBusy}
        help={help}
        onChange={async (agents) => {
          setIsBusy(true);
          await save(() => onSave(agents));
          setIsBusy(false);
        }}
      />
      {problem !== null && (
        <p role="alert" className="text-error text-small">
          {problem}
        </p>
      )}
      {said}
    </div>
  );
}
