import type { ReactNode } from "react";
import { formatWait } from "../../../lib/format";
import type { Issue, PullRequest } from "../../../lib/session";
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

function Panel({
  title,
  line,
  children,
}: {
  title: string;
  line: string;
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
    </>
  );
}

export function PullRequestDetails({ pr }: { pr: PullRequest }) {
  const [review, reviewColor] = reviews[pr.review];
  const [sync, syncColor] = syncs[pr.sync];
  const [checks, checksColor] = pr.checks
    ? checksText(pr.checks)
    : ["None", ""];
  // Merged and closed pull requests wait for nothing.
  const isActive = pr.state === "open" || pr.state === "draft";
  return (
    <Panel title={pr.title} line={`PR #${pr.number} · ${states[pr.state]}`}>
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

function Since({ at }: { at: number }) {
  return <> for {useNow((now) => formatWait(now - at))}</>;
}

export function IssueDetails({ issue }: { issue: Issue }) {
  return (
    <Panel title={issue.title} line={`GitHub issue #${issue.number}`}>
      {issue.blocked && (
        <Row label="Blocked" color={bad}>
          Yes
        </Row>
      )}
      <Row label="Status">
        {issue.status ?? "None"}
        {issue.status !== null && issue.statusSince !== null && (
          <Since at={issue.statusSince} />
        )}
      </Row>
      <Row label="Assigned to">
        {issue.assignee ?? "Nobody"}
        {issue.otherAssignees > 0 && ` and ${issue.otherAssignees} more`}
      </Row>
      <Row label="Labels">{issue.labels.join(", ") || "None"}</Row>
    </Panel>
  );
}
