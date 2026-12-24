import { Segmented } from "../../components/Segmented";
import type { Tool } from "../../lib/session";

export type Where = "deckhand" | "desktop";

const labels: Record<Tool, string> = {
  claude: "In Claude desktop",
  codex: "In the Codex app",
};

/** Without the tool's desktop app it is Deckhand, whatever was chosen before. */
export function placeFor(
  chosen: Where,
  tool: Tool | null,
  desktops: Tool[],
): Where {
  return tool !== null && desktops.includes(tool) ? chosen : "deckhand";
}

/** Where a new session runs. */
export function WhereChoice({
  tool,
  value,
  onChange,
}: {
  tool: Tool;
  value: Where;
  onChange: (where: Where) => void;
}) {
  return (
    <div className="flex flex-wrap items-center gap-2">
      <Segmented
        legend="Where it runs"
        options={[
          { value: "deckhand", label: "In Deckhand" },
          { value: "desktop", label: labels[tool] },
        ]}
        value={value}
        onChange={onChange}
      />
      {value === "desktop" && (
        <span className="text-small text-ink-soft">
          The prompt is filled in, and you send it there
        </span>
      )}
    </div>
  );
}
