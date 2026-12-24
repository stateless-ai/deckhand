import {
  type ReactNode,
  useCallback,
  useEffect,
  useRef,
  useState,
} from "react";
import { problemFrom } from "../../lib/agents";

const SHOWN_FOR = 2000;

/** Saves something and says "Saved", or what is wrong with it. */
export function useSaving(): {
  /** True when it was saved. */
  save: (work: () => Promise<void>) => Promise<boolean>;
  problem: string | null;
  forget: () => void;
  said: ReactNode;
} {
  const [isSaved, setIsSaved] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  /** Only the last change may say something. */
  const last = useRef(0);

  useEffect(() => {
    if (!isSaved) return;
    const timer = window.setTimeout(() => setIsSaved(false), SHOWN_FOR);
    return () => window.clearTimeout(timer);
  }, [isSaved]);

  const save = useCallback(async (work: () => Promise<void>) => {
    last.current += 1;
    const mine = last.current;
    setIsSaved(false);
    let wrong: string | null = null;
    try {
      await work();
    } catch (error) {
      wrong = problemFrom(error);
    }
    if (mine === last.current) {
      setProblem(wrong);
      setIsSaved(wrong === null);
    }
    return wrong === null;
  }, []);

  const forget = useCallback(() => {
    last.current += 1;
    setProblem(null);
    setIsSaved(false);
  }, []);

  const said = (
    <>
      <span role="status" className="text-finished text-small">
        {isSaved && "Saved"}
      </span>
      {problem !== null && (
        <span role="alert" className="break-words text-error text-small">
          {problem}
        </span>
      )}
    </>
  );
  return { save, problem, forget, said };
}
