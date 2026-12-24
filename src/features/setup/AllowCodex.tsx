import { APP_NAME } from "../../lib/app";

/** Codex runs the hooks only after the user has allowed them. */
export function AllowCodex({ isWaiting }: { isWaiting: boolean }) {
  return (
    <>
      <p className="text-body">
        Codex asks once before it tells {APP_NAME} about its sessions.
      </p>
      <ol className="list-decimal pl-5 text-body">
        <li>Start codex in a terminal</li>
        <li>Choose “Trust all and continue”</li>
        <li>Send it any message</li>
      </ol>
      <p
        role="status"
        className={
          isWaiting ? "text-ink-soft text-small" : "text-finished text-small"
        }
      >
        {isWaiting ? (
          "Waiting for Codex…"
        ) : (
          <>
            <span aria-hidden="true">✓ </span>Codex is connected
          </>
        )}
      </p>
    </>
  );
}
