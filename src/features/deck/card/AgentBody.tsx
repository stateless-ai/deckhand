import type { ReactNode } from "react";
import { Terminal } from "../../terminal/Terminal";

/** The inside of a card whose agent runs in Deckhand: mostly its terminal. */
export function AgentBody({
  agent,
  outside,
  title,
  path,
  folder,
  reason,
  reasonColor,
  problem,
  question,
  onLeaveTerminal,
}: {
  agent: string;
  /** The size of its window outside Deckhand, or null. */
  outside: { columns: number; rows: number } | null;
  title: string;
  path: string;
  folder: string;
  reason: string | null;
  reasonColor: string;
  problem: string | null;
  question: ReactNode;
  onLeaveTerminal: () => void;
}) {
  return (
    <>
      {/* One line, to leave the room to the terminal. */}
      <div className="mt-1 flex min-w-0 shrink-0 items-baseline gap-2">
        <h2 className="truncate font-semibold text-title" title={path}>
          {title}
        </h2>
        {reason !== null ? (
          <p className={`min-w-0 truncate text-small ${reasonColor}`}>
            {reason}
          </p>
        ) : (
          folder !== title && (
            <span className="min-w-0 truncate text-small text-ink-soft">
              {folder}
            </span>
          )
        )}
      </div>
      {question}
      {problem !== null && (
        <p role="alert" className="mt-1 shrink-0 text-small text-error">
          {problem}
        </p>
      )}
      <div className="mt-2 min-h-0 flex-1">
        <Terminal
          agent={agent}
          outside={outside}
          label={`Terminal: ${title}`}
          onLeave={onLeaveTerminal}
        />
      </div>
    </>
  );
}
