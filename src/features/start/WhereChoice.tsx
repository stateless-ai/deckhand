import { Segmented } from "../../components/Segmented";
import type { Tool } from "../../lib/session";

export type Where = "deckhand" | "desktop";

const labels: Record<Tool, string> = {
  claude: "In Claude desktop",
  codex: "In Codex desktop",
};

/** Where each tool can start. */
type Places = { desktops: Tool[]; terminals: Tool[] };

/** When there is just one place it is that one, whatever was chosen before. */
export function placeFor(
  chosen: Where,
  tool: Tool | null,
  places: Places | null,
): Where {
  if (tool === null || !places?.desktops.includes(tool)) return "deckhand";
  return places.terminals.includes(tool) ? chosen : "desktop";
}

/** Where a new session runs. */
export function WhereChoice({
  tool,
  hasTerminal,
  value,
  onChange,
}: {
  tool: Tool;
  /** It can start in Deckhand too. */
  hasTerminal: boolean;
  value: Where;
  onChange: (where: Where) => void;
}) {
  return (
    <div className="flex flex-wrap items-center gap-2">
      {hasTerminal ? (
        <Segmented
          legend="Where it runs"
          options={[
            { value: "deckhand", label: "In Deckhand" },
            { value: "desktop", label: labels[tool] },
          ]}
          value={value}
          onChange={onChange}
        />
      ) : (
        <span className="text-body">{labels[tool]}</span>
      )}
      {value === "desktop" && (
        <span className="text-small text-ink-soft">
          The prompt is filled in, and you send it there
        </span>
      )}
    </div>
  );
}
