import type { ReactNode } from "react";

export const choice = "rounded-card border border-line px-2 py-0.5 text-ink";

/** What a button on the card has to say or to ask, under the card's first line. */
export function NoticeBox({
  isProblem = false,
  close,
  onClose,
  children,
}: {
  isProblem?: boolean;
  /** Null when it cannot be closed right now. */
  close: "OK" | "Cancel" | null;
  onClose: () => void;
  children: ReactNode;
}) {
  return (
    <div
      role={isProblem ? "alert" : "status"}
      className="mt-2 flex shrink-0 flex-wrap items-center gap-2 rounded-card bg-raised p-2 text-small"
    >
      {children}
      {close !== null && (
        <button
          type="button"
          onClick={onClose}
          className="rounded-card px-1 text-ink-soft"
        >
          {close}
        </button>
      )}
    </div>
  );
}

/** One sentence or two, with nothing to choose. */
export function Message({
  text,
  isProblem = false,
}: {
  text: string;
  isProblem?: boolean;
}) {
  return (
    <p
      className={`min-w-40 flex-1 break-words ${isProblem ? "text-error" : ""}`}
    >
      {text}
    </p>
  );
}
