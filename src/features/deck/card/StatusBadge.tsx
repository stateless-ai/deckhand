import { formatWait } from "../../../lib/format";
import type { Status } from "../../../lib/session";
import { useNow } from "../../../lib/use-now";

// Statuses worth noticing get a solid fill. The idle ones stay grey.
const idle = "bg-raised text-ink-soft";

const looks: Record<
  Status,
  { word: string; icon: string; text: string; fill: string }
> = {
  starting: { word: "Starting", icon: "○", text: "text-starting", fill: idle },
  working: {
    word: "Working",
    icon: "◐",
    text: "text-working",
    fill: "bg-working text-on-status",
  },
  needs_you: {
    word: "Needs you",
    icon: "!",
    text: "text-needs-you",
    fill: "bg-needs-you-fill text-on-needs-you",
  },
  finished: {
    word: "Finished",
    icon: "✓",
    text: "text-finished",
    fill: "bg-finished text-on-status",
  },
  error: {
    word: "Error",
    icon: "✕",
    text: "text-error",
    fill: "bg-error text-on-status",
  },
  quiet: { word: "Quiet", icon: "–", text: "text-ink-soft", fill: idle },
  lost: { word: "Lost", icon: "?", text: "text-ink-soft", fill: idle },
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
  /** Drops the background, for lists where many badges sit together. */
  compact?: boolean;
}) {
  const { word, icon, text, fill } = looks[status];
  const look = compact ? text : `rounded-full px-2 py-0.5 ${fill}`;
  return (
    <span
      className={`inline-flex shrink-0 items-center gap-1 whitespace-nowrap font-semibold text-small ${look}`}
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
