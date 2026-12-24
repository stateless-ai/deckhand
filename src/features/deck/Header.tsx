import type { Ref } from "react";
import { Segmented } from "../../components/Segmented";
import { APP_NAME } from "../../lib/app";
import type { Session } from "../../lib/session";
import type { ColumnCount } from "../../lib/settings";

export type Panel = "start" | "work";

const notInDemo = "Not part of the demo";
const button = "rounded-card border border-line px-2 py-1 text-small text-ink";

export const columnOptions = ([2, 3, 4] as const).map((value) => ({
  value,
  label: String(value),
}));

function Disabled({ label, hint }: { label: string; hint: string }) {
  return (
    <button
      type="button"
      aria-disabled="true"
      title={hint}
      className="cursor-not-allowed rounded-card border border-line px-2 py-1 text-small text-ink-faint"
    >
      {label}
    </button>
  );
}

export function Header(props: {
  sessions: readonly Session[];
  isDemo: boolean;
  onLeaveDemo: () => void;
  columns: ColumnCount;
  onColumnsChange: (columns: ColumnCount) => void;
  /** Which panel is open below the header. */
  panel: Panel | null;
  onToggle: (panel: Panel) => void;
  onSettings: () => void;
  startButton: Ref<HTMLButtonElement>;
  workButton: Ref<HTMLButtonElement>;
}) {
  const { sessions, isDemo, onLeaveDemo, columns, onColumnsChange } = props;
  const { panel, onToggle, onSettings, startButton, workButton } = props;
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
        <>
          <span className="rounded-full bg-raised px-2 py-0.5 text-small text-ink-soft">
            Demo data
          </span>
          <button
            type="button"
            onClick={onLeaveDemo}
            className="rounded-card border border-line px-2 py-1 text-small text-ink"
          >
            Leave demo
          </button>
        </>
      )}

      <div className="flex items-center gap-3 text-small">
        <span className="text-working">{working} working</span>
        <span className="text-needs-you">
          {needsYou === 1 ? "1 needs you" : `${needsYou} need you`}
        </span>
        <span className="text-finished">{finished} finished</span>
      </div>

      <div className="ml-auto flex flex-wrap items-center gap-2">
        <Segmented
          legend="Columns"
          options={columnOptions}
          value={columns}
          onChange={onColumnsChange}
        />
      </div>

      {isDemo ? (
        // Would show real repos next to made-up cards.
        <>
          <Disabled label="New agent" hint={notInDemo} />
          <Disabled label="My work" hint={notInDemo} />
        </>
      ) : (
        <>
          <button
            ref={startButton}
            type="button"
            aria-expanded={panel === "start"}
            onClick={() => onToggle("start")}
            className={button}
          >
            New agent
          </button>
          <button
            ref={workButton}
            type="button"
            aria-expanded={panel === "work"}
            onClick={() => onToggle("work")}
            className={button}
          >
            My work
          </button>
        </>
      )}
      <button type="button" onClick={onSettings} className={button}>
        Settings
      </button>
    </header>
  );
}
