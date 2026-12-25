import { useState } from "react";
import type { AgentName } from "../../lib/settings";
import { AgentList } from "./AgentList";
import { ToolHelp } from "./ToolHelp";
import { labels } from "./ToolRow";
import { useSaving } from "./use-saving";
import { useTools } from "./use-tools";

const unknown = {
  isFound: false,
  about: null,
  note: null,
  command: null,
  canInstall: true,
};

/** Which agents are offered, saved at once. Checking one that is missing
 * installs it. */
export function AgentsInUse({
  chosen,
  onSave,
}: {
  chosen: readonly AgentName[];
  onSave: (agents: AgentName[]) => Promise<void>;
}) {
  const [isBusy, setIsBusy] = useState(false);
  const { state, problem, install } = useTools();
  const { save, said } = useSaving();

  const help = (name: AgentName) => {
    const going = state?.installs[name];
    const known = state?.tools?.find(({ id }) => id === name);
    // Checked before more was found out about it.
    const tool = known ?? (going?.installing ? { ...unknown, id: name } : null);
    if (tool === null) return null;
    const { canInstall } = tool;
    return (
      <ToolHelp
        // The user checked it, so there is no need to say what it is for.
        tool={canInstall ? { ...tool, note: null } : tool}
        name={labels[name].name}
        installing={going?.installing}
        problem={going?.problem}
        onInstall={canInstall ? () => install([name]) : null}
      />
    );
  };

  return (
    <div className="flex flex-col gap-1">
      <AgentList
        chosen={chosen}
        installed={state?.agents ?? null}
        isBusy={isBusy}
        help={help}
        onChange={async (agents) => {
          setIsBusy(true);
          const isSaved = await save(() => onSave(agents));
          setIsBusy(false);
          const added = agents.filter(
            (name) =>
              !chosen.includes(name) && !(state?.agents ?? []).includes(name),
          );
          if (isSaved && added.length > 0) install(added);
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
