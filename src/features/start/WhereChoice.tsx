import { Segmented } from "../../components/Segmented";
import type { Tool } from "../../lib/session";

export type Where = "deckhand" | "claude";

const options = [
  { value: "deckhand", label: "In Deckhand" },
  { value: "claude", label: "In Claude desktop" },
] as const;

/** Codex cannot run in Claude desktop, whatever was chosen before. */
export function placeFor(
  chosen: Where,
  tool: Tool | null,
  hasClaudeDesktop: boolean,
): Where {
  return tool === "claude" && hasClaudeDesktop ? chosen : "deckhand";
}

/** Where a new Claude Code session runs. */
export function WhereChoice({
  value,
  onChange,
}: {
  value: Where;
  onChange: (where: Where) => void;
}) {
  return (
    <div className="flex flex-wrap items-center gap-2">
      <Segmented
        legend="Where it runs"
        options={options}
        value={value}
        onChange={onChange}
      />
      {value === "claude" && (
        <span className="text-small text-ink-soft">
          The prompt is filled in, and you send it there
        </span>
      )}
    </div>
  );
}
