import { formatWait } from "../../../lib/format";
import type { Session } from "../../../lib/session";
import { useNow } from "../../../lib/use-now";
import { Chips } from "./Chips";
import { StatusBadge } from "./StatusBadge";
import { SubagentList } from "./SubagentList";

function UpdatedAge({ at }: { at: number }) {
  const age = useNow((now) => formatWait(now - at));
  return <span className="text-small text-ink-faint">Updated {age}</span>;
}

const tool: Record<Session["tool"], { label: string; color: string }> = {
  claude: { label: "Claude Code", color: "text-claude" },
  codex: { label: "Codex", color: "text-codex" },
};

export function Card(props: {
  session: Session;
  onClose: (id: string) => void;
}) {
  const { session, onClose } = props;
  const {
    id,
    tool: toolName,
    model,
    title,
    path,
    branch,
    status,
    reason,
    needsYouSince,
    message,
    runsInDeckhand,
    subagents,
    pullRequest,
    issue,
    git,
    updatedAt,
  } = session;

  const segments = path.split("/");
  const folder = segments[segments.length - 1] || path;
  const dimmed = status === "quiet" || status === "lost";
  // Subagents need room too, so the message gives some up.
  const clamp = subagents.length > 0 ? "line-clamp-2" : "line-clamp-4";
  const edge =
    status === "needs_you"
      ? "border-needs-you-fill shadow-glow"
      : status === "error"
        ? "border-error"
        : "border-line";
  const reasonColor =
    status === "needs_you"
      ? "text-needs-you"
      : status === "error"
        ? "text-error"
        : "text-ink-soft";

  return (
    <article
      aria-label={title}
      className={`flex h-full flex-col overflow-hidden rounded-card border bg-card p-(--card-pad) ${edge}`}
    >
      <div className="flex min-w-0 items-center gap-2">
        <span
          className={`shrink-0 font-medium text-body ${tool[toolName].color}`}
        >
          {tool[toolName].label}
        </span>
        {model !== null && (
          <span className="min-w-0 truncate text-small text-ink-soft">
            {model}
          </span>
        )}
        <span className="ml-auto flex shrink-0 items-center gap-2">
          <StatusBadge status={status} needsYouSince={needsYouSince} />
          <button
            type="button"
            aria-label={`Remove card: ${title}`}
            onClick={() => onClose(id)}
            className="rounded-card text-body text-ink-soft"
          >
            ×
          </button>
        </span>
      </div>

      <h2 className="mt-2 truncate text-title" title={path}>
        {title}
      </h2>
      <div className="truncate text-small text-ink-soft">
        {folder}
        {branch !== null && <> · {branch}</>}
      </div>

      {reason !== null && (
        <p className={`mt-1 truncate text-body ${reasonColor}`}>{reason}</p>
      )}

      <div
        className={`mt-2 min-h-0 flex-1 overflow-hidden ${dimmed ? "opacity-75" : ""}`}
      >
        {message !== null ? (
          runsInDeckhand ? (
            <div className="rounded-card border border-line bg-terminal p-2 font-mono">
              <div className="text-small text-ink-faint">Terminal preview</div>
              <div dir="auto" className={`${clamp} break-words text-body`}>
                {message}
              </div>
            </div>
          ) : (
            <div dir="auto" className={`${clamp} break-words text-body`}>
              {message}
            </div>
          )
        ) : (
          <div className="text-body text-ink-soft">
            {status === "starting" ? "Nothing asked yet" : "No messages yet"}
          </div>
        )}
      </div>

      {subagents.length > 0 && (
        <div className="mt-2 max-h-1/2 shrink-0 overflow-y-auto">
          <SubagentList subagents={subagents} />
        </div>
      )}

      <div className="mt-2 flex min-w-0 items-center gap-2">
        <Chips pullRequest={pullRequest} issue={issue} git={git} />
        <span className="ml-auto shrink-0">
          <UpdatedAge at={updatedAt} />
        </span>
      </div>
    </article>
  );
}
