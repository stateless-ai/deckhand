import { useState } from "react";
import { formatWait } from "../../../lib/format";
import type { Subagent } from "../../../lib/session";
import { useNow } from "../../../lib/use-now";
import { StatusBadge } from "./StatusBadge";

const VISIBLE = 3;

function Row({ subagent }: { subagent: Subagent }) {
  const age = useNow((now) => formatWait(now - subagent.updatedAt));
  return (
    <li className="flex min-w-0 items-center gap-2">
      <span className="shrink-0 text-small text-ink-soft">{subagent.type}</span>
      <StatusBadge status={subagent.status} needsYouSince={null} compact />
      {subagent.line !== null && (
        <span
          className="min-w-0 flex-1 truncate text-small"
          title={subagent.line}
        >
          {subagent.line}
        </span>
      )}
      <span className="ml-auto shrink-0 text-small text-ink-faint">{age}</span>
    </li>
  );
}

export function SubagentList(props: { subagents: readonly Subagent[] }) {
  const { subagents } = props;
  const [showAll, setShowAll] = useState(false);

  if (subagents.length === 0) {
    return null;
  }

  const hidden = subagents.length - VISIBLE;
  const shown = showAll ? subagents : subagents.slice(0, VISIBLE);

  return (
    <div className="min-w-0">
      <ul
        aria-label="Subagents"
        className="flex min-w-0 flex-col gap-0.5 text-body"
      >
        {shown.map((subagent) => (
          <Row key={subagent.id} subagent={subagent} />
        ))}
      </ul>
      {hidden > 0 && (
        <button
          type="button"
          aria-expanded={showAll}
          onClick={() => setShowAll((value) => !value)}
          className="rounded-card text-small text-ink-soft"
        >
          {showAll ? "Show fewer" : `+${hidden} more`}
        </button>
      )}
    </div>
  );
}
