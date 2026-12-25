import { useEffect, useState } from "react";
import { problemFrom } from "../../lib/agents";
import { type AgentName, loadAgents } from "../../lib/settings";
import { AgentList } from "./AgentList";
import { useSaving } from "./use-saving";

/** Which agents are offered, saved at once. */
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
  return (
    <div className="flex flex-col gap-1">
      <AgentList
        chosen={chosen}
        installed={installed}
        isBusy={isBusy}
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
