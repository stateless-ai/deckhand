import type { ReactNode } from "react";
import { formatWait } from "../../../lib/format";
import type { GitWarning, Issue, PullRequest } from "../../../lib/session";
import { useNow } from "../../../lib/use-now";

const good = "text-finished";
const bad = "text-error";
const warn = "text-needs-you";

const states: Record<PullRequest["state"], string> = {
  open: "Open",
  draft: "Draft",
  merged: "Merged",
  closed: "Closed",
};

const reviews: Record<PullRequest["review"], [text: string, color: string]> = {
  approved: ["Approved", good],
  changes_requested: ["Changes requested", bad],
  more_needed: ["More approvals needed", warn],
  needed: ["Review needed", warn],
  none: ["No reviews yet", ""],
};

const syncs: Record<PullRequest["sync"], [text: string, color: string]> = {
  up_to_date: ["Up to date", good],
  behind: ["Behind the target branch", warn],
  conflicts: ["Has conflicts", bad],
};

function checksText({
  passed,
  total,
  failing,
}: NonNullable<PullRequest["checks"]>): [text: string, color: string] {
  if (failing.length > 0) {
    return [`${failing.length} failing: ${failing.join(", ")}`, bad];
  }
  if (passed < total) return [`${passed} of ${total} done`, warn];
  return ["All passing", good];
}

function commits(count: number): string {
  return count === 1 ? "1 commit" : `${count} commits`;
}

function Row({
  label,
  color = "",
  children,
}: {
  label: string;
  color?: string;
  children: ReactNode;
}) {
  return (
    <>
      <dt className="text-ink-soft">{label}</dt>
      <dd className={`min-w-0 break-words ${color}`}>{children}</dd>
    </>
  );
}

function Age({ at }: { at: number }) {
  return <>{useNow((now) => formatWait(now - at))}</>;
}

function Panel({
  title,
  line,
  asOf = null,
  children,
}: {
  title: string;
  line: string;
  asOf?: number | null;
  children: ReactNode;
}) {
  return (
    <>
      <p className="break-words font-semibold" dir="auto">
        {title}
      </p>
      <p className="mb-2 text-small text-ink-soft">{line}</p>
      <dl className="grid grid-cols-[auto_1fr] gap-x-3 gap-y-1 text-small">
        {children}
      </dl>
      <AsOf at={asOf} />
    </>
  );
}

/** Said when GitHub does not answer, so what is shown may be old. */
function AsOf({ at }: { at: number | null }) {
  if (at === null) return null;
  return (
    <p className="mt-2 text-small text-ink-soft">
      GitHub does not answer. Last checked <Age at={at} /> ago.
    </p>
  );
}

export function PullRequestDetails({
  pr,
  asOf,
}: {
  pr: PullRequest;
  asOf: number | null;
}) {
  const [review, reviewColor] = reviews[pr.review];
  const [sync, syncColor] = syncs[pr.sync];
  const [checks, checksColor] = pr.checks
    ? checksText(pr.checks)
    : ["None", ""];
  // Merged and closed pull requests wait for nothing.
  const isActive = pr.state === "open" || pr.state === "draft";
  return (
    <Panel
      title={pr.title}
      line={`PR #${pr.number} · ${states[pr.state]}`}
      asOf={asOf}
    >
      <Row label="Branch">
        {pr.branch} → {pr.target}
      </Row>
      <Row label="Checks" color={checksColor}>
        {checks}
      </Row>
      {isActive && (
        <>
          <Row label="Review" color={reviewColor}>
            {review}
          </Row>
          <Row label="Sync" color={syncColor}>
            {sync}
          </Row>
        </>
      )}
      {pr.bots.map((bot) => (
        <Row key={bot.name} label={bot.name}>
          {bot.verdict}
          {bot.olderCommit && (
            <span className="text-ink-soft"> (older commit)</span>
          )}
        </Row>
      ))}
      <Row label="Comments">{pr.comments}</Row>
      <Row label="Size">
        <span className={good}>+{pr.additions}</span>{" "}
        <span className={bad}>−{pr.deletions}</span> in {pr.files}{" "}
        {pr.files === 1 ? "file" : "files"}
      </Row>
    </Panel>
  );
}

export function IssueDetails({
  issue,
  asOf,
}: {
  issue: Issue;
  asOf: number | null;
}) {
  return (
    <Panel
      title={issue.title}
      line={`GitHub issue #${issue.number}`}
      asOf={asOf}
    >
      {issue.blocked && (
        <Row label="Blocked" color={bad}>
          Yes
        </Row>
      )}
      {issue.status !== null && (
        <Row label="Status">
          {issue.status}
          {issue.statusSince !== null && (
            <>
              {" "}
              for <Age at={issue.statusSince} />
            </>
          )}
        </Row>
      )}
      <Row label="Assigned to">
        {issue.assignee ?? "Nobody"}
        {issue.otherAssignees > 0 && ` and ${issue.otherAssignees} more`}
      </Row>
      <Row label="Labels">{issue.labels.join(", ") || "None"}</Row>
    </Panel>
  );
}

export function GitDetails({
  git,
  branch,
}: {
  git: GitWarning;
  branch: string | null;
}) {
  const more = git.uncommittedFiles - git.files.length;
  return (
    <Panel title="Work that is only on this Mac" line={branch ?? "No branch"}>
      <Row label="Pushed to">
        {git.neverPushed ? "Nowhere yet" : (git.remoteBranch ?? "Unknown")}
      </Row>
      <Row label="Not pushed">{commits(git.unpushedCommits)}</Row>
      {git.behind > 0 && <Row label="Behind">{commits(git.behind)}</Row>}
      {git.uncommittedFiles > 0 && (
        <Row label="Not committed">
          <ul>
            {git.files.map((file) => (
              <li key={file} dir="auto">
                {file}
              </li>
            ))}
            {more > 0 && <li>and {more} more</li>}
          </ul>
        </Row>
      )}
    </Panel>
  );
}
