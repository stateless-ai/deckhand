import { invoke } from "@tauri-apps/api/core";
import { z } from "zod";

const questionSchema = z.object({
  /** Options that are not taken along. Null when they cannot be read. */
  leftOut: z.array(z.string()).nullable(),
  /** The app macOS will ask about. */
  asks: z.string().nullable(),
});
export type BringInQuestion = z.infer<typeof questionSchema>;

/** What to ask before a session is moved. Rejects like `agents.ts`, also when
 * the session cannot be moved. */
export async function loadBringIn(card: string): Promise<BringInQuestion> {
  return questionSchema.parse(await invoke("get_bring_in", { card }));
}

/** Moves the session. Returns the id of the agent it is now. */
export async function bringIn(card: string): Promise<string> {
  return z.string().parse(await invoke("bring_in", { card }));
}

/** Shows an agent in the tab it came from, too. Returns what the user should
 * know when that did not work. */
export async function showInOldTab(agent: string): Promise<string | null> {
  return z
    .string()
    .nullable()
    .parse(await invoke("show_in_old_tab", { agent }));
}
