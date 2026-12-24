import { type ReactNode, useEffect, useState } from "react";
import { HoverLink } from "../../components/HoverLink";
import {
  loadPullRequest,
  troubleFrom,
  type WorkRow as WorkRowData,
} from "../../lib/my-work";
import type { PullRequest } from "../../lib/session";
import { PullRequestDetails } from "../deck/card/details";
import { StartForm } from "../start/StartForm";
import { troubleText } from "./trouble";

const FRESH_MS = 2 * 60_000;

/** Answers of the last minutes, so pointing at a row again asks nothing. */
const loaded = new Map<string, { pr: PullRequest | null; at: number }>();

/** For tests. */
export function clearLoaded() {
  loaded.clear();
}

function fresh(key: string) {
  const known = loaded.get(key);
  return known && Date.now() - known.at < FRESH_MS ? known : null;
}

/** Asks for a pull request only when somebody looks at it. */
function LazyDetails({ repo, number }: { repo: string; number: number }) {
  const key = `${repo}#${number}`;
  const [found, setFound] = useState(() => fresh(key));
  const [problem, setProblem] = useState<string | null>(null);

  useEffect(() => {
    if (fresh(key)) return;
    let gone = false;
    loadPullRequest(repo, number).then(
      (pr) => {
        const answer = { pr, at: Date.now() };
        loaded.set(key, answer);
        if (!gone) setFound(answer);
      },
      (error: unknown) => {
        if (!gone) setProblem(troubleText(troubleFrom(error)).text);
      },
    );
    return () => {
      gone = true;
    };
  }, [key, repo, number]);

  if (problem !== null) return <p className="text-error">{problem}</p>;
  if (found === null) return <p className="text-ink-soft">Loading…</p>;
  if (found.pr === null) return <p>GitHub does not know this pull request.</p>;
  return <PullRequestDetails pr={found.pr} asOf={null} />;
}

function IssueSummary({ row }: { row: WorkRowData }) {
  return (
    <>
      <p className="break-words font-semibold" dir="auto">
        {row.title}
      </p>
      <p className="text-small text-ink-soft">
        {row.repo} #{row.number}
      </p>
      {row.labels.length > 0 && (
        <p className="mt-2 text-small">Labels: {row.labels.join(", ")}</p>
      )}
      {row.blocked && <p className="mt-1 text-small text-error">Blocked</p>}
    </>
  );
}

const action = "rounded-card border border-line px-2 py-0.5 text-small";

/** One pull request or issue in My work. */
export function WorkRow({
  row,
  agentId,
  onGoToAgent,
  onStarted,
}: {
  row: WorkRowData;
  /** The card that already works on it. */
  agentId: string | null;
  onGoToAgent: (id: string) => void;
  onStarted: (agent: string) => void;
}): ReactNode {
  const [isStarting, setStarting] = useState(false);
  const { branch } = row;
  const kind = row.kind ?? row.labels.join(", ");
  return (
    <li className="flex flex-col gap-1 border-t border-line py-2">
      <div className="flex min-w-0 items-center gap-2">
        <HoverLink
          href={row.url}
          className="min-w-0 truncate text-body text-ink hover:underline"
          details={
            branch === null ? (
              <IssueSummary row={row} />
            ) : (
              <LazyDetails repo={row.repo} number={row.number} />
            )
          }
        >
          {row.title}
        </HoverLink>
        <span className="ml-auto flex shrink-0">
          {agentId === null ? (
            <button
              type="button"
              aria-expanded={isStarting}
              onClick={() => setStarting((open) => !open)}
              className={`${action} text-ink`}
            >
              Start agent
            </button>
          ) : (
            <button
              type="button"
              onClick={() => onGoToAgent(agentId)}
              className={`${action} text-ink`}
            >
              Go to agent
            </button>
          )}
        </span>
      </div>
      <div className="flex min-w-0 items-center gap-2 text-small text-ink-soft">
        {branch === null ? (
          <>
            <span className="shrink-0">Issue #{row.number}</span>
            {kind && <span className="min-w-0 truncate">{kind}</span>}
            {row.blocked && <span className="text-error">Blocked</span>}
          </>
        ) : (
          <>
            <span className="shrink-0 rounded-full bg-pr-fill px-2 py-0.5 text-pr">
              PR #{row.number}
              {row.isDraft && " draft"}
            </span>
            <span className="min-w-0 truncate">{row.repo}</span>
            <span
              className="min-w-12 truncate rounded-full bg-branch-fill px-2 py-0.5 text-branch"
              title={branch}
            >
              {branch}
            </span>
          </>
        )}
      </div>
      {isStarting && agentId === null && (
        <StartForm
          row={row}
          onCancel={() => setStarting(false)}
          onStarted={onStarted}
        />
      )}
    </li>
  );
}
