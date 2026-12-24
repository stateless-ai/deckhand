const button = "rounded-card border border-line px-2 py-0.5 text-small";

/** Asked before an agent that still runs is quit. */
export function QuitQuestion({
  title,
  isQuitting,
  onQuit,
  onCancel,
}: {
  title: string;
  isQuitting: boolean;
  onQuit: () => void;
  onCancel: () => void;
}) {
  return (
    <div
      role="alertdialog"
      aria-label={`Quit ${title}`}
      className="mt-2 flex shrink-0 flex-wrap items-center gap-2 rounded-card bg-raised p-2 text-small"
    >
      <p className="min-w-40 flex-1">
        Quit this agent? Its work stops. You can resume the conversation later.
      </p>
      <button
        type="button"
        aria-disabled={isQuitting}
        onClick={onQuit}
        className={`${button} text-error`}
      >
        {isQuitting ? "Quitting…" : "Quit"}
      </button>
      {!isQuitting && (
        <button
          type="button"
          onClick={onCancel}
          className={`${button} text-ink`}
        >
          Cancel
        </button>
      )}
    </div>
  );
}
