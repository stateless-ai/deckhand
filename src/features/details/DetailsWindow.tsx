import { useEffect, useRef, useState } from "react";
import { problemFrom } from "../../lib/agents";
import {
  type Head,
  loadOlder,
  type Update,
  watchDetails,
} from "../../lib/details";
import { agentName, toolLook } from "../../lib/tool-look";
import { StatusBadge } from "../deck/card/StatusBadge";
import { type Shown, withOlder, withUpdate } from "./conversation";
import { Timeline } from "./Timeline";

type State = Pick<Update, "head" | "hasGaps" | "problem"> & { shown: Shown };

/** One conversation, only for reading. */
export function DetailsWindow() {
  const [state, setState] = useState<State | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const isLoading = useRef(false);

  useEffect(
    () =>
      watchDetails(
        ({ head, hasGaps, problem, ...page }) =>
          setState((now) => ({
            head,
            hasGaps,
            problem,
            shown: withUpdate(now?.shown ?? null, page),
          })),
        (error) => {
          console.error("The conversation could not be followed", error);
          setProblem("This conversation cannot be shown");
        },
      ),
    [],
  );

  function onOlder() {
    const first = state?.shown.entries[0]?.id;
    if (isLoading.current || first === undefined || first === 0) return;
    isLoading.current = true;
    loadOlder(first)
      .then((page) => {
        setState((now) => now && { ...now, shown: withOlder(now.shown, page) });
      })
      .catch((error: unknown) => setProblem(problemFrom(error)))
      .finally(() => {
        isLoading.current = false;
      });
  }

  const said = problem ?? state?.problem ?? null;
  return (
    <main className="flex h-screen flex-col">
      {state !== null && <Top head={state.head} />}
      {said !== null && (
        <p role="alert" className="bg-card px-4 py-2 text-error text-small">
          {said}
        </p>
      )}
      {state?.hasGaps && (
        <p className="bg-raised px-4 py-1 text-ink-soft text-small">
          Some entries could not be shown
        </p>
      )}
      {state !== null &&
        (state.shown.entries.length === 0 ? (
          <p className="m-auto text-body text-ink-soft">Nothing asked yet</p>
        ) : (
          <Timeline
            shown={state.shown}
            isActive={
              !state.head.hasEnded &&
              (state.head.status === "working" ||
                state.head.status === "needs_you")
            }
            onOlder={onOlder}
          />
        ))}
      {state?.head.hasEnded && (
        <p
          role="status"
          className="border-line border-t bg-card px-4 py-2 text-center text-ink-soft text-small"
        >
          This session has ended
        </p>
      )}
    </main>
  );
}

function Top({ head }: { head: Head }) {
  const { tool, place, model, title, path, branch, session } = head;
  const { status, reason, needsYouSince, hasEnded } = head;
  return (
    <header className="shrink-0 border-line border-b bg-card px-4 py-3">
      <div className="flex min-w-0 items-center gap-2">
        <span
          className={`shrink-0 font-semibold text-body ${toolLook[tool].color}`}
        >
          {agentName(tool, place)}
        </span>
        {model !== null && (
          <span className="min-w-0 truncate text-ink-soft text-small">
            {model}
          </span>
        )}
        <span className="ml-auto flex shrink-0 items-center gap-2">
          {!hasEnded && reason !== null && (
            <span className="text-ink-soft text-small">{reason}</span>
          )}
          {!hasEnded && (
            <StatusBadge status={status} needsYouSince={needsYouSince} />
          )}
        </span>
      </div>
      <h1 className="mt-1 break-words font-semibold text-title">{title}</h1>
      <div className="mt-1 flex min-w-0 flex-wrap items-center gap-x-3 gap-y-1 text-ink-soft text-small">
        <span className="min-w-0 truncate" title={path}>
          {path}
        </span>
        {branch !== null && (
          <span className="min-w-0 truncate rounded-full bg-branch-fill px-2 text-branch">
            {branch}
          </span>
        )}
        <SessionId id={session} />
      </div>
    </header>
  );
}

function SessionId({ id }: { id: string }) {
  const [said, setSaid] = useState<string | null>(null);

  useEffect(() => {
    if (said === null) return;
    const timer = setTimeout(() => setSaid(null), 2000);
    return () => clearTimeout(timer);
  }, [said]);

  return (
    <span className="flex min-w-0 items-center gap-1">
      <span className="truncate font-mono">{id}</span>
      <button
        type="button"
        aria-label="Copy the session's id"
        className="shrink-0 rounded-card border border-line px-1.5 hover:bg-raised"
        onClick={() => {
          navigator.clipboard.writeText(id).then(
            () => setSaid("Copied"),
            (error: unknown) => {
              console.error("The id was not copied", error);
              setSaid("Not copied");
            },
          );
        }}
      >
        {said ?? "Copy"}
      </button>
    </span>
  );
}
