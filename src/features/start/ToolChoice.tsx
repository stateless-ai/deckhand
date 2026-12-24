import { Segmented } from "../../components/Segmented";
import type { Tool } from "../../lib/session";

const labels: Record<Tool, string> = { claude: "Claude Code", codex: "Codex" };

/** Which agent to start. Nothing to choose when there is just one. */
export function ToolChoice({
  tools,
  value,
  onChange,
}: {
  tools: readonly Tool[];
  value: Tool;
  onChange: (tool: Tool) => void;
}) {
  if (tools.length < 2) return null;
  return (
    <div className="flex">
      <Segmented
        legend="Agent"
        options={tools.map((tool) => ({ value: tool, label: labels[tool] }))}
        value={value}
        onChange={onChange}
      />
    </div>
  );
}
