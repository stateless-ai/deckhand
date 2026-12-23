import { HoverLink } from "../../../components/HoverLink";
import type { GitWarning, PullRequest, Session } from "../../../lib/session";
import { IssueDetails, PullRequestDetails } from "./details";

const pill = "truncate rounded-full px-2 py-0.5 text-small";
const linkPill = `${pill} bg-raised text-ink hover:underline`;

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
    <ul className="flex min-w-0 gap-1">
      {pullRequest && (
        <li className="flex shrink-0">
          <HoverLink
            href={pullRequest.url}
            className={linkPill}
            details={<PullRequestDetails pr={pullRequest} />}
          >
            {pullRequestLabel(pullRequest)}
          </HoverLink>
        </li>
      )}
      {issue && (
        <li className="flex shrink-0">
          <HoverLink
            href={issue.url}
            className={linkPill}
            details={<IssueDetails issue={issue} />}
          >
            Issue #{issue.number}
          </HoverLink>
        </li>
      )}
      {gitText && (
        <li
          className={`${pill} bg-needs-you/15 text-needs-you`}
          title={gitText}
        >
          {gitText}
        </li>
      )}
    </ul>
  );
}
