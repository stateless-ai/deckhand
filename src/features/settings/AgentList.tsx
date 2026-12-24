import type { Tool } from "../../lib/session";

const agents: { name: Tool; label: string }[] = [
  { name: "claude", label: "Claude Code" },
  { name: "codex", label: "Codex" },
];

export function AgentList({
  chosen,
  isBusy,
  onChange,
}: {
  /** The agents that are checked. */
  chosen: readonly Tool[];
  /** Something is being saved. */
  isBusy: boolean;
  onChange: (chosen: Tool[]) => void;
}) {
  return (
    <ul className="flex flex-col gap-1">
      {agents.map(({ name, label }) => {
        const isChecked = chosen.includes(name);
        return (
          <li key={name}>
            <label className="flex items-center gap-2 text-body">
              <input
                type="checkbox"
                checked={isChecked}
                disabled={isBusy || (isChecked && chosen.length === 1)}
                onChange={(event) => {
                  const next = event.target.checked
                    ? [...chosen, name]
                    : chosen.filter((agent) => agent !== name);
                  onChange(
                    agents.map((a) => a.name).filter((a) => next.includes(a)),
                  );
                }}
              />
              {label}
            </label>
          </li>
        );
      })}
    </ul>
  );
}
