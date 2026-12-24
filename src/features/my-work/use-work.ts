import { useCallback, useEffect, useRef, useState } from "react";
import {
  loadWork,
  type Trouble,
  troubleFrom,
  type Work,
  type WorkGroup,
} from "../../lib/my-work";

const REFRESH_MS = 5 * 60_000;

export type WorkState = {
  /** The last list that arrived. Null before the first one. */
  work: Work | null;
  /** When that was, in milliseconds since the epoch. */
  at: number | null;
  /** Why the latest try failed. */
  trouble: Trouble | null;
  loading: boolean;
};

const empty: WorkState = { work: null, at: null, trouble: null, loading: true };

/** Without gh or a sign-in, an old list would only be misleading. */
function hidesList({ kind }: Trouble): boolean {
  return kind === "missing" || kind === "signed_out" || kind === "settings";
}

/**
 * One list of My work: loaded at once, every 5 minutes, and with `refresh`.
 * Each list has its own state, so one that fails does not hide the others.
 */
export function useWork(group: WorkGroup): WorkState & {
  refresh: () => void;
} {
  const [state, setState] = useState(empty);
  const running = useRef(false);
  const gone = useRef(false);

  const refresh = useCallback(() => {
    if (running.current) return;
    running.current = true;
    setState((old) => ({ ...old, loading: true }));
    loadWork(group)
      .then(
        (work): Partial<WorkState> => ({ work, at: Date.now(), trouble: null }),
        (error: unknown): Partial<WorkState> => {
          const trouble = troubleFrom(error);
          return hidesList(trouble)
            ? { work: null, at: null, trouble }
            : { trouble };
        },
      )
      .then((change) => {
        running.current = false;
        if (!gone.current) {
          setState((old) => ({ ...old, ...change, loading: false }));
        }
      });
  }, [group]);

  useEffect(() => {
    gone.current = false;
    refresh();
    const timer = setInterval(refresh, REFRESH_MS);
    return () => {
      gone.current = true;
      clearInterval(timer);
    };
  }, [refresh]);

  return { ...state, refresh };
}
