import { Channel, invoke } from "@tauri-apps/api/core";
import { z } from "zod";
import { sessionSchema } from "./session";

const count = z.number().int().nonnegative();

const entrySchema = z.discriminatedUnion("kind", [
  z.object({ id: count, kind: z.literal("prompt"), text: z.string() }),
  z.object({ id: count, kind: z.literal("reply"), text: z.string() }),
  z.object({ id: count, kind: z.literal("note"), text: z.string() }),
  z.object({
    id: count,
    kind: z.literal("step"),
    line: z.string(),
    state: z.enum(["running", "done", "failed"]),
    changes: z.array(
      z.object({ path: z.string(), added: count, removed: count }),
    ),
  }),
]);
export type Entry = z.infer<typeof entrySchema>;
export type StepEntry = Extract<Entry, { kind: "step" }>;

const pageSchema = z.object({
  /** Another one than before means that everything was read anew. */
  edition: count,
  entries: z.array(entrySchema),
});
export type Page = z.infer<typeof pageSchema>;

const headSchema = sessionSchema
  .pick({
    tool: true,
    place: true,
    model: true,
    title: true,
    path: true,
    branch: true,
    status: true,
    reason: true,
    needsYouSince: true,
  })
  .extend({ session: z.string(), hasEnded: z.boolean() });
export type Head = z.infer<typeof headSchema>;

const updateSchema = pageSchema.extend({
  head: headSchema,
  /** Some entries were not understood. */
  hasGaps: z.boolean(),
  problem: z.string().nullable(),
});
export type Update = z.infer<typeof updateSchema>;

const openedSchema = z.object({
  input: z.string().nullable(),
  output: z.string().nullable(),
  files: z.array(
    z.object({
      path: z.string(),
      hunks: z.array(
        z.object({
          oldStart: count,
          newStart: count,
          /** Each begins with "+", "-" or a space. */
          lines: z.array(z.string()),
        }),
      ),
    }),
  ),
  moreFiles: count,
  isCut: z.boolean(),
});
export type Opened = z.infer<typeof openedSchema>;

/** Opens the conversation on a card in a window of its own. */
export async function openConversation(card: string): Promise<void> {
  await invoke("open_details", { card });
}

/** Calls onUpdate with the end of this window's conversation, and then with
 * what changes, until the returned function is called. */
export function watchDetails(
  onUpdate: (update: Update) => void,
  onError: (error: unknown) => void,
): () => void {
  let stopped = false;
  const output = new Channel<unknown>();
  output.onmessage = (payload) => {
    if (stopped) return;
    const update = updateSchema.safeParse(payload);
    if (update.success) onUpdate(update.data);
    else onError(update.error);
  };
  invoke("watch_details", { output }).catch((error: unknown) => {
    if (!stopped) onError(error);
  });
  return () => {
    stopped = true;
  };
}

/** The entries before this one. */
export async function loadOlder(before: number): Promise<Page> {
  return pageSchema.parse(await invoke("get_older_details", { before }));
}

/** The output of a step and what it changed. */
export async function loadStep(id: number): Promise<Opened> {
  return openedSchema.parse(await invoke("get_step", { id }));
}
