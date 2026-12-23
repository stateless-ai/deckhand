import { useId } from "react";
import { APP_NAME } from "../../lib/app";
import type { Session } from "../../lib/session";

export type ColumnCount = 2 | 3 | 4;

const columnOptions: readonly ColumnCount[] = [2, 3, 4];
const actions = ["New agent", "My work", "Settings"] as const;
const comingSoon = "Coming in a later version";

export function Header(props: {
  sessions: readonly Session[];
  isDemo: boolean;
  columns: ColumnCount;
  onColumnsChange: (columns: ColumnCount) => void;
}) {
  const { sessions, isDemo, columns, onColumnsChange } = props;
  const name = useId();
  const working = sessions.filter(
    (session) => session.status === "working",
  ).length;
  const needsYou = sessions.filter(
    (session) => session.status === "needs_you",
  ).length;
  const finished = sessions.filter(
    (session) => session.status === "finished",
  ).length;

  return (
    <header className="flex flex-wrap items-center gap-x-3 gap-y-1 border-b border-line bg-card px-(--deck-gap) py-2">
      <h1 className="text-title font-medium">{APP_NAME}</h1>

      {isDemo && (
        <span className="rounded-card border border-line px-1.5 py-0.5 text-small text-ink-soft">
          Demo data
        </span>
      )}

      <div className="flex items-center gap-3 text-small">
        <span className="text-working">{working} working</span>
        <span className="text-needs-you">
          {needsYou === 1 ? "1 needs you" : `${needsYou} need you`}
        </span>
        <span className="text-finished">{finished} finished</span>
      </div>

      <fieldset className="ml-auto flex items-center gap-0.5 rounded-card border border-line p-0.5">
        <legend className="sr-only">Columns</legend>
        {columnOptions.map((option) => (
          <label key={option} className="cursor-pointer">
            <input
              type="radio"
              name={name}
              value={option}
              checked={columns === option}
              onChange={() => onColumnsChange(option)}
              className="peer sr-only"
            />
            <span
              className={`block rounded-card px-2 py-0.5 text-small peer-focus-visible:outline-2 peer-focus-visible:outline-focus ${
                columns === option ? "bg-raised text-ink" : "text-ink-soft"
              }`}
            >
              {option}
            </span>
          </label>
        ))}
      </fieldset>

      {actions.map((label) => (
        <button
          key={label}
          type="button"
          aria-disabled="true"
          title={comingSoon}
          className="cursor-not-allowed rounded-card border border-line px-2 py-1 text-small text-ink-faint"
        >
          {label}
        </button>
      ))}
    </header>
  );
}
