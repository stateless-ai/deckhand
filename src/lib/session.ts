import { z } from "zod";

/** Times are milliseconds since the epoch. */
const time = z.number().int().nonnegative();
const count = z.number().int().nonnegative();

export const toolSchema = z.enum(["claude", "codex"]);
export type Tool = z.infer<typeof toolSchema>;

export const statusSchema = z.enum([
  "starting",
  "working",
  "needs_you",
  "finished",
  "error",
  "quiet",
  "lost",
]);
export type Status = z.infer<typeof statusSchema>;

export const subagentSchema = z.object({
  id: z.string().min(1),
  type: z.string(),
  status: statusSchema,
  line: z.string().nullable(),
  updatedAt: time,
});
export type Subagent = z.infer<typeof subagentSchema>;

/** Only https links are ever opened. */
const link = z.url({ protocol: /^https$/ });

/** Rows in My work only ever lead to GitHub. */
export const githubLink = z.url({
  protocol: /^https$/,
  hostname: /^github\.com$/,
});

export const pullRequestSchema = z.object({
  number: z.number().int().positive(),
  title: z.string(),
  url: link,
  state: z.enum(["open", "draft", "merged", "closed"]),
  branch: z.string(),
  target: z.string(),
  /** Null when the repo runs no checks. */
  checks: z
    .object({
      passed: count,
      total: count,
      failing: z.array(z.string()),
    })
    .nullable(),
  /** People only. Bots are listed separately and never count as approval. */
  review: z.enum([
    "approved",
    "changes_requested",
    "more_needed",
    "needed",
    "none",
  ]),
  bots: z.array(
    z.object({
      name: z.string(),
      verdict: z.string(),
      /** The verdict was for an earlier commit than the current one. */
      olderCommit: z.boolean(),
    }),
  ),
  sync: z.enum(["up_to_date", "behind", "conflicts"]),
  /** From people, not bots. */
  comments: count,
  additions: count,
  deletions: count,
  files: count,
});
export type PullRequest = z.infer<typeof pullRequestSchema>;

export const issueSchema = z.object({
  number: z.number().int().positive(),
  title: z.string(),
  url: link,
  labels: z.array(z.string()),
  status: z.string().nullable(),
  statusSince: time.nullable(),
  assignee: z.string().nullable(),
  otherAssignees: count,
  blocked: z.boolean(),
});
export type Issue = z.infer<typeof issueSchema>;

/** Work that could be lost. Null on the session when there is none. */
export const gitWarningSchema = z.object({
  uncommittedFiles: count,
  unpushedCommits: count,
  neverPushed: z.boolean(),
  /** The branch it follows, such as "origin/main". */
  remoteBranch: z.string().nullable(),
  /** Commits on the remote branch that are missing here. */
  behind: count,
  /** The first few changed files. */
  files: z.array(z.string()),
});
export type GitWarning = z.infer<typeof gitWarningSchema>;

/** Where a session runs that Deckhand did not start. */
const placeSchema = z.object({
  kind: z.enum(["terminal", "editor", "claude", "codex", "app"]),
  /** The app's name, such as "Ghostty". */
  app: z.string(),
});
export type Place = z.infer<typeof placeSchema>;

export const sessionSchema = z.object({
  id: z.string().min(1),
  tool: toolSchema,
  model: z.string().nullable(),
  title: z.string(),
  path: z.string(),
  branch: z.string().nullable(),
  status: statusSchema,
  /** Why it needs you or failed, for example "Needs permission". */
  reason: z.string().nullable(),
  /** When it started waiting. Set only while status is needs_you. */
  needsYouSince: time.nullable(),
  /** The latest message or activity. */
  message: z.string().nullable(),
  /** Set for agents that run in Deckhand, with their terminal. */
  agent: z
    .object({
      id: z.string().min(1),
      /** With an error. Its last screen is still there. */
      hasEnded: z.boolean(),
      /** The window outside Deckhand that shows it too, and sets its size. */
      outside: z
        .object({
          app: z.string(),
          columns: z.number().int().positive(),
          rows: z.number().int().positive(),
        })
        .nullable(),
    })
    .nullable(),
  /** Where any other session runs. Null when that is not known. */
  place: placeSchema.nullable(),
  subagents: z.array(subagentSchema),
  pullRequest: pullRequestSchema.nullable(),
  issue: issueSchema.nullable(),
  git: gitWarningSchema.nullable(),
  /** When GitHub last answered. Set only while it does not answer. */
  githubAsOf: time.nullable(),
  startedAt: time,
  updatedAt: time,
});
export type Session = z.infer<typeof sessionSchema>;
