import { useEffect, useState } from "react";
import { problemFrom } from "../../lib/agents";
import { loadStep, type Opened, type StepEntry } from "../../lib/details";
import { Changes } from "./Changes";

const box =
  "max-h-96 overflow-auto whitespace-pre-wrap break-words rounded-card bg-raised p-2 font-mono text-small";

/** One line for something Claude did. A click shows all of it. */
export function Step({
  entry,
  isActive,
}: {
  entry: StepEntry;
  /** The session still works, so a step without an answer is running. */
  isActive: boolean;
}) {
  const { id, line, state, changes } = entry;
  const [isOpen, setIsOpen] = useState(false);
  const isRunning = state === "running" && isActive;
  const added = changes.reduce((sum, change) => sum + change.added, 0);
  const removed = changes.reduce((sum, change) => sum + change.removed, 0);

  return (
    <div className="min-w-0">
      <button
        type="button"
        aria-expanded={isOpen}
        onClick={() => setIsOpen(!isOpen)}
        className={`flex w-full min-w-0 items-baseline gap-2 rounded-card px-1 py-0.5 text-left text-small hover:bg-raised ${state === "failed" ? "text-error" : "text-ink-soft"}`}
      >
        <span aria-hidden="true" className="w-3 shrink-0 text-center">
          {isOpen ? "▾" : "▸"}
        </span>
        <span className="min-w-0 truncate">{line}</span>
        {changes.length > 1 && (
          <span className="shrink-0">{changes.length} files</span>
        )}
        {(added > 0 || removed > 0) && (
          <span className="shrink-0 tabular-nums">
            {added > 0 && <span className="text-finished">+{added}</span>}
            {added > 0 && removed > 0 && " "}
            {removed > 0 && <span className="text-error">−{removed}</span>}
          </span>
        )}
        {isRunning && <span className="shrink-0 text-working">Running</span>}
        {state === "failed" && <span className="shrink-0">Failed</span>}
      </button>
      {/* Read again when the answer comes while it is open. */}
      {isOpen && <Inside key={state} id={id} isRunning={isRunning} />}
    </div>
  );
}

function Inside({ id, isRunning }: { id: number; isRunning: boolean }) {
  const [opened, setOpened] = useState<Opened | null>(null);
  const [problem, setProblem] = useState<string | null>(null);

  useEffect(() => {
    let isGone = false;
    loadStep(id)
      .then((found) => {
        if (!isGone) setOpened(found);
      })
      .catch((error: unknown) => {
        if (!isGone) setProblem(problemFrom(error));
      });
    return () => {
      isGone = true;
    };
  }, [id]);

  if (problem !== null) {
    return (
      <p role="alert" className="ml-6 py-1 text-error text-small">
        {problem}
      </p>
    );
  }
  if (opened === null) return null;
  const { input, output, files, moreFiles, isCut } = opened;
  const isEmpty = output === null && files.length === 0;
  return (
    <div className="mt-1 mb-2 ml-6 flex min-w-0 flex-col gap-2">
      {input !== null && <pre className={box}>{input}</pre>}
      {files.map((file) => (
        <Changes key={file.path} file={file} />
      ))}
      {/* The answer to an edit only repeats what the changes say. */}
      {output !== null && (input !== null || files.length === 0) && (
        <pre className={box}>{output}</pre>
      )}
      {isEmpty && (
        <p className="text-ink-soft text-small">
          {isRunning ? "No output yet" : "No output"}
        </p>
      )}
      {moreFiles > 0 && (
        <p className="text-ink-soft text-small">
          {moreFiles === 1 ? "1 more file" : `${moreFiles} more files`} changed
        </p>
      )}
      {isCut && (
        <p className="text-ink-soft text-small">
          It is too long to show all of it
        </p>
      )}
    </div>
  );
}
