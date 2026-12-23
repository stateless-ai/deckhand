import type { GitWarning, PullRequest, Session } from "../../../lib/session";

const chip =
  "whitespace-nowrap rounded-full border border-line px-2 py-0.5 text-small";

function pullRequestLabel({ number, state }: PullRequest): string {
  return state === "open" ? `PR #${number}` : `PR #${number} ${state}`;
}

function gitLabel(git: GitWarning): string {
  const parts: string[] = [];
  if (git.uncommittedFiles > 0) {
    parts.push(`${git.uncommittedFiles} uncommitted`);
  }
  if (git.neverPushed) parts.push("never pushed");
  else if (git.unpushedCommits > 0) {
    parts.push(`${git.unpushedCommits} unpushed`);
  }
  return parts.join(", ");
}

/** Shown only when there is something to say. */
export function Chips({
  pullRequest,
  issue,
  git,
}: Pick<Session, "pullRequest" | "issue" | "git">) {
  const gitText = git ? gitLabel(git) : "";
  if (!pullRequest && !issue && !gitText) return null;
  return (
    <ul className="flex min-w-0 flex-wrap gap-1">
      {pullRequest && (
        <li className={`${chip} text-ink-soft`}>
          {pullRequestLabel(pullRequest)}
        </li>
      )}
      {issue && (
        <li className={`${chip} text-ink-soft`} title={issue.title}>
          Issue #{issue.number}
        </li>
      )}
      {gitText && <li className={`${chip} text-needs-you`}>{gitText}</li>}
    </ul>
  );
}
