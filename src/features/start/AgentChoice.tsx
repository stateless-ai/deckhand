import { Segmented } from "../../components/Segmented";
import type { Tool } from "../../lib/session";
import type { AgentName } from "../../lib/settings";
import { agents } from "../../lib/tool-look";

export type Agent = (typeof agents)[number];

/** Those that can start, each terminal version and desktop app by itself. */
export function offered(
  places: { desktops: Tool[]; terminals: Tool[] } | null,
): Agent[] {
  if (places === null) return [];
  return agents.filter(({ tool, isDesktop }) =>
    (isDesktop ? places.desktops : places.terminals).includes(tool),
  );
}

/** Which agent to start. Nothing to choose when there is just one. */
export function AgentChoice({
  all,
  value,
  onChange,
}: {
  all: readonly Agent[];
  value: Agent;
  onChange: (name: AgentName) => void;
}) {
  return (
    <div className="flex flex-col items-start gap-1">
      {all.length > 1 ? (
        <Segmented
          legend="Agent"
          options={all.map(({ name, label }) => ({ value: name, label }))}
          value={value.name}
          onChange={onChange}
        />
      ) : (
        <span className="text-body">{value.label}</span>
      )}
      {value.isDesktop && (
        <span className="text-ink-soft text-small">
          The prompt is filled in, and you send it there
        </span>
      )}
    </div>
  );
}
