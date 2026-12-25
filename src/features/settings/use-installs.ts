import { useCallback, useEffect, useRef, useState } from "react";
import { problemFrom } from "../../lib/agents";
import { type InstalledTool, installTool } from "../../lib/settings";
import type { Installing } from "./ToolHelp";

type Id = InstalledTool["id"];
type State = { installing: Installing | null; problem: string | null };

const NOT_FOUND =
  "Homebrew says that it is installed, but it was not found on this Mac";
const waiting: Installing = { step: "waiting", megabytes: null };

/** Installs one tool after another, and says how each one goes. `look` looks
 * again for what is there, and returns null when that failed. */
export function useInstalls(look: () => Promise<InstalledTool[] | null>) {
  const [states, setStates] = useState<Partial<Record<Id, State>>>({});
  const turn = useRef<Promise<void>>(Promise.resolve());
  const isGone = useRef(false);

  useEffect(() => {
    isGone.current = false;
    return () => {
      isGone.current = true;
    };
  }, []);

  const install = useCallback(
    (id: Id) => {
      const set = (installing: Installing | null, problem: string | null) => {
        if (isGone.current) return;
        setStates((all) => ({ ...all, [id]: { installing, problem } }));
      };
      set(waiting, null);
      turn.current = turn.current.then(async () => {
        try {
          await installTool(id, (progress) => set(progress, null));
          // The row stays busy until the tool is found.
          const found = await look();
          const isMissing = found?.some((one) => one.id === id && !one.isFound);
          set(null, isMissing ? NOT_FOUND : null);
        } catch (error) {
          set(null, problemFrom(error));
        }
      });
    },
    [look],
  );

  return { states, install };
}
