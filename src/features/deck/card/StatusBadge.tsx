import { formatWait } from "../../../lib/format";
import type { Status } from "../../../lib/session";
import { useNow } from "../../../lib/use-now";

const looks: Record<Status, { word: string; icon: string; color: string }> = {
  starting: { word: "Starting", icon: "○", color: "text-starting" },
  working: { word: "Working", icon: "◐", color: "text-working" },
  needs_you: { word: "Needs you", icon: "!", color: "text-needs-you" },
  finished: { word: "Finished", icon: "✓", color: "text-finished" },
  error: { word: "Error", icon: "✕", color: "text-error" },
  quiet: { word: "Quiet", icon: "–", color: "text-ink-faint" },
  lost: { word: "Lost", icon: "?", color: "text-ink-faint" },
};

function WaitTime({ since }: { since: number }) {
  return <span>{useNow((now) => formatWait(now - since))}</span>;
}

export function StatusBadge({
  status,
  needsYouSince,
  compact = false,
}: {
  status: Status;
  needsYouSince: number | null;
  /** Drops the outline, for lists where many badges sit together. */
  compact?: boolean;
}) {
  const { word, icon, color } = looks[status];
  return (
    <span
      className={`inline-flex shrink-0 items-center gap-1 whitespace-nowrap font-medium text-small ${compact ? "" : "rounded-full border border-current px-2 py-0.5"} ${color}`}
    >
      <span
        aria-hidden="true"
        className={
          status === "working"
            ? "inline-block motion-safe:animate-spin"
            : undefined
        }
      >
        {icon}
      </span>
      <span>{word}</span>
      {status === "needs_you" && needsYouSince !== null && (
        <WaitTime since={needsYouSince} />
      )}
    </span>
  );
}
