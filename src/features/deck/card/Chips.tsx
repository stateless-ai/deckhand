import { HoverLink } from "../../../components/HoverLink";
import type { GitWarning, PullRequest, Session } from "../../../lib/session";
import { GitDetails, IssueDetails, PullRequestDetails } from "./details";

const pill = "truncate rounded-full px-2 py-0.5 text-small";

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
  branch,
  issue,
  git,
  githubAsOf,
}: Pick<Session, "pullRequest" | "branch" | "issue" | "git" | "githubAsOf">) {
  const gitText = git ? gitLabel(git) : "";
  if (!pullRequest && !branch && !issue && !gitText) return null;
  return (
    <ul className="flex min-w-0 items-center gap-2">
      {pullRequest && (
        <li className="flex shrink-0">
          <HoverLink
            href={pullRequest.url}
            className={`${pill} bg-pr-fill text-pr hover:underline`}
            details={<PullRequestDetails pr={pullRequest} asOf={githubAsOf} />}
          >
            {pullRequestLabel(pullRequest)}
          </HoverLink>
        </li>
      )}
      {branch && (
        <li
          className={`${pill} min-w-12 bg-branch-fill text-branch`}
          title={branch}
        >
          {branch}
        </li>
      )}
      {issue && (
        <li className="flex shrink-0">
          <HoverLink
            href={issue.url}
            className="text-small text-ink-soft hover:underline"
            details={<IssueDetails issue={issue} asOf={githubAsOf} />}
          >
            Issue #{issue.number}
          </HoverLink>
        </li>
      )}
      {git && gitText && (
        <li className="flex min-w-0">
          <HoverLink
            href={null}
            className="truncate text-small text-ink-soft"
            details={<GitDetails git={git} branch={branch} />}
          >
            {gitText}
          </HoverLink>
        </li>
      )}
    </ul>
  );
}
