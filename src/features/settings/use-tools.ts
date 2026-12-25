import { useCallback, useEffect, useState } from "react";
import { problemFrom } from "../../lib/agents";
import {
  type InstalledTool,
  installTools,
  lookForTools,
  type ToolsState,
  watchTools,
} from "../../lib/settings";

export type ToolsHere = {
  /** Null until the first answer. */
  state: ToolsState | null;
  problem: string | null;
  look: () => void;
  install: (tools: readonly InstalledTool["id"][]) => void;
};

/** What is on this Mac and what is being installed, the same in every window.
 * Only once in a window. */
export function useTools(): ToolsHere {
  const [state, setState] = useState<ToolsState | null>(null);
  const [problem, setProblem] = useState<string | null>(null);

  useEffect(
    () =>
      watchTools(
        (next) => {
          setState(next);
          setProblem(null);
        },
        (error) => setProblem(problemFrom(error)),
      ),
    [],
  );

  const attempt = useCallback((work: Promise<void>) => {
    setProblem(null);
    work.catch((error: unknown) => setProblem(problemFrom(error)));
  }, []);
  const look = useCallback(() => attempt(lookForTools()), [attempt]);
  const install = useCallback(
    (tools: readonly InstalledTool["id"][]) => attempt(installTools(tools)),
    [attempt],
  );

  // The user may have installed something elsewhere.
  useEffect(() => {
    window.addEventListener("focus", look);
    return () => window.removeEventListener("focus", look);
  }, [look]);

  return { state, problem, look, install };
}
