import { invoke } from "@tauri-apps/api/core";
import { z } from "zod";
import { githubLink, type PullRequest, pullRequestSchema } from "./session";

export type WorkGroup = "mine" | "reviews" | "issues";

const rowSchema = z.object({
  number: z.number().int().positive(),
  /** Written by other people. Show it as plain text only. */
  title: z.string(),
  url: githubLink,
  /** "owner/name" */
  repo: z.string(),
  /** Only pull requests have one. */
  branch: z.string().nullable(),
  isDraft: z.boolean(),
  /** The type of an issue, such as "Bug". */
  kind: z.string().nullable(),
  labels: z.array(z.string()),
  blocked: z.boolean(),
});
export type WorkRow = z.infer<typeof rowSchema>;

export const workSchema = z.object({
  rows: z.array(rowSchema),
  /** GitHub has more than the list shows. */
  more: z.boolean(),
});
export type Work = z.infer<typeof workSchema>;

/** Why GitHub did not answer. */
export const troubleSchema = z.discriminatedUnion("kind", [
  z.object({ kind: z.literal("missing") }),
  z.object({ kind: z.literal("signed_out") }),
  z.object({ kind: z.literal("limited") }),
  z.object({ kind: z.literal("offline") }),
  z.object({ kind: z.literal("too_slow") }),
  z.object({ kind: z.literal("settings"), reason: z.string() }),
  z.object({ kind: z.literal("other"), reason: z.string() }),
]);
export type Trouble = z.infer<typeof troubleSchema>;

/** Turns whatever was thrown into a trouble that can be shown. */
export function troubleFrom(error: unknown): Trouble {
  const known = troubleSchema.safeParse(error);
  if (known.success) return known.data;
  console.error("My work could not be read", error);
  return { kind: "other", reason: "Something went wrong in the app" };
}

/** One list of My work. Rejects with something for `troubleFrom`. */
export async function loadWork(group: WorkGroup): Promise<Work> {
  return workSchema.parse(await invoke("get_my_work", { group }));
}

/** The details of one pull request, or null when GitHub does not know it. */
export async function loadPullRequest(
  repo: string,
  number: number,
): Promise<PullRequest | null> {
  const found = await invoke("get_pull_request", { repo, number });
  return pullRequestSchema.nullable().parse(found);
}
