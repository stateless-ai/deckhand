import type { ReactNode } from "react";
import type { PullRequest } from "../lib/session";
import { HoverLink } from "./HoverLink";

const pill = "truncate rounded-full px-2 py-0.5 text-small";

/** Shows its details on hover and opens GitHub, wherever it is. */
export function PullRequestPill({
  url,
  number,
  state,
  details,
}: Pick<PullRequest, "url" | "number" | "state"> & { details: ReactNode }) {
  return (
    <HoverLink
      href={url}
      className={`${pill} shrink-0 bg-pr-fill text-pr hover:underline`}
      details={details}
    >
      {state === "open" ? `PR #${number}` : `PR #${number} ${state}`}
    </HoverLink>
  );
}

export function BranchPill({ branch }: { branch: string }) {
  return (
    <span
      className={`${pill} min-w-12 bg-branch-fill text-branch`}
      title={branch}
    >
      {branch}
    </span>
  );
}

/** A plain link, not a pill, so it stays quieter than the pull request. */
export function IssueLink({
  url,
  number,
  details,
}: {
  url: string;
  number: number;
  details: ReactNode;
}) {
  return (
    <HoverLink
      href={url}
      className="shrink-0 text-small text-ink-soft hover:underline"
      details={details}
    >
      Issue #{number}
    </HoverLink>
  );
}
