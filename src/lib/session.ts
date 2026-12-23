import { z } from "zod";

/** Times are milliseconds since the epoch. */
const time = z.number().int().nonnegative();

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

export const pullRequestSchema = z.object({
  number: z.number().int().positive(),
  state: z.enum(["open", "draft", "merged", "closed"]),
});
export type PullRequest = z.infer<typeof pullRequestSchema>;

export const issueSchema = z.object({
  number: z.number().int().positive(),
  title: z.string(),
});
export type Issue = z.infer<typeof issueSchema>;

/** Work that could be lost. Null on the session when there is none. */
export const gitWarningSchema = z.object({
  uncommittedFiles: z.number().int().nonnegative(),
  unpushedCommits: z.number().int().nonnegative(),
  neverPushed: z.boolean(),
});
export type GitWarning = z.infer<typeof gitWarningSchema>;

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
  runsInDeckhand: z.boolean(),
  subagents: z.array(subagentSchema),
  pullRequest: pullRequestSchema.nullable(),
  issue: issueSchema.nullable(),
  git: gitWarningSchema.nullable(),
  startedAt: time,
  updatedAt: time,
});
export type Session = z.infer<typeof sessionSchema>;
