import { HoverLink } from "../../../components/HoverLink";
import {
  BranchPill,
  IssueLink,
  PullRequestPill,
} from "../../../components/Pills";
import type { GitWarning, Session } from "../../../lib/session";
import { GitDetails, IssueDetails, PullRequestDetails } from "./details";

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
          <PullRequestPill
            {...pullRequest}
            details={<PullRequestDetails pr={pullRequest} asOf={githubAsOf} />}
          />
        </li>
      )}
      {branch && (
        <li className="flex min-w-12">
          <BranchPill branch={branch} />
        </li>
      )}
      {issue && (
        <li className="flex shrink-0">
          <IssueLink
            {...issue}
            details={<IssueDetails issue={issue} asOf={githubAsOf} />}
          />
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
