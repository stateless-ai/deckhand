import type { AgentName } from "../../lib/settings";

const agents: { name: AgentName; label: string }[] = [
  { name: "claude", label: "Claude Code" },
  { name: "claudeDesktop", label: "Claude desktop" },
  { name: "codex", label: "Codex" },
  { name: "codexDesktop", label: "Codex desktop" },
];

export function AgentList({
  chosen,
  installed,
  isBusy,
  onChange,
}: {
  /** The agents that are checked. */
  chosen: readonly AgentName[];
  /** Those on this Mac. Null while they are looked for. */
  installed: readonly AgentName[] | null;
  /** Something is being saved. */
  isBusy: boolean;
  onChange: (chosen: AgentName[]) => void;
}) {
  return (
    <ul className="flex flex-col gap-1">
      {agents.map(({ name, label }) => {
        const isChecked = chosen.includes(name);
        const notInstalled = installed !== null && !installed.includes(name);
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
              {notInstalled ? " (not installed)" : null}
            </label>
          </li>
        );
      })}
    </ul>
  );
}
