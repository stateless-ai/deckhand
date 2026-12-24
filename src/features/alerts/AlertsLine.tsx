import { useEffect, useState } from "react";
import { canTurnOnAlerts, turnOnAlerts } from "../../lib/alerts";
import { APP_NAME } from "../../lib/app";

/** Offers alerts for as long as macOS has not asked the user about them. */
export function AlertsLine() {
  const [isOpen, setOpen] = useState(false);
  const [isAsking, setAsking] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);

  useEffect(() => {
    let left = false;
    canTurnOnAlerts()
      .then((can) => {
        if (!left) setOpen(can);
      })
      .catch((error: unknown) => {
        console.error("Whether alerts are on is not known", error);
      });
    return () => {
      left = true;
    };
  }, []);

  async function ask() {
    setAsking(true);
    setProblem(null);
    try {
      await turnOnAlerts();
      setOpen(false);
    } catch (error) {
      setProblem(String(error));
    }
    setAsking(false);
  }

  if (!isOpen) return null;
  return (
    <div className="flex flex-wrap items-center gap-x-3 gap-y-1 border-b border-line bg-card px-(--deck-gap) py-2 text-body text-ink-soft">
      <p>{APP_NAME} can tell you when an agent needs you.</p>
      <button
        type="button"
        disabled={isAsking}
        onClick={ask}
        className="rounded-card border border-line bg-raised px-2 py-0.5 text-body text-ink"
      >
        Turn on alerts
      </button>
      {problem !== null && (
        <p role="alert" className="text-error">
          macOS did not turn them on: {problem}
        </p>
      )}
    </div>
  );
}
