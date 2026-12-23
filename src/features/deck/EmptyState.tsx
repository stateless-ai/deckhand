const comingSoon = "Coming in a later version";

export function EmptyState(props: { onTryDemo: () => void }) {
  const { onTryDemo } = props;
  return (
    <div className="flex h-full flex-col items-center justify-center gap-2 text-center">
      <h2 className="text-title">No sessions yet</h2>
      <p className="text-body text-ink-soft">
        Claude Code and Codex sessions on this Mac will appear here as cards.
      </p>
      <div className="mt-2 flex items-center gap-2">
        <button
          type="button"
          onClick={onTryDemo}
          className="rounded-card border border-line bg-raised px-3 py-1.5 text-body text-ink"
        >
          Try demo mode
        </button>
        <button
          type="button"
          aria-disabled="true"
          title={comingSoon}
          className="cursor-not-allowed rounded-card border border-line px-3 py-1.5 text-body text-ink-faint"
        >
          Start an agent
        </button>
      </div>
    </div>
  );
}
