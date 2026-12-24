import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { z } from "zod";
import { sessionSchema } from "./session";
import { columnsSchema } from "./settings";

export const deckSchema = z.object({
  isDemo: z.boolean(),
  sessions: z.array(sessionSchema),
  /** What the user should know, in whole sentences. */
  problems: z.array(z.string()),
  /** Where agents open outside Deckhand. Null until the user chose. */
  terminal: z.string().nullable(),
  columns: columnsSchema,
  /** The first steps are shown instead of the cards. */
  needsSetup: z.boolean(),
  /** Codex has not reported anything yet. It asks the user before it does. */
  waitsForCodex: z.boolean(),
});
export type DeckState = z.infer<typeof deckSchema>;

/**
 * Calls onDeck with the deck now and after every change, until the returned
 * function is called. Anything that goes wrong is given to onError.
 */
export function watchDeck(
  onDeck: (deck: DeckState) => void,
  onError: (error: unknown) => void,
): () => void {
  let stopped = false;
  let changed = false;

  function receive(payload: unknown) {
    if (stopped) return;
    const deck = deckSchema.safeParse(payload);
    if (deck.success) onDeck(deck.data);
    else onError(deck.error);
  }

  const listening = listen("deck-changed", ({ payload }) => {
    changed = true;
    receive(payload);
  });
  listening
    .then(() => invoke("get_deck"))
    // A change that arrived in the meantime is newer than this answer.
    .then((payload) => {
      if (!changed) receive(payload);
    })
    .catch((error: unknown) => {
      if (!stopped) onError(error);
    });

  return () => {
    stopped = true;
    listening
      .then((stopListening) => stopListening())
      // Already reported above: listening never started.
      .catch(() => {});
  };
}

export async function startDemo(): Promise<void> {
  await invoke("start_demo");
}

export async function leaveDemo(): Promise<void> {
  await invoke("leave_demo");
}

export async function closeSession(id: string): Promise<void> {
  await invoke("close_session", { id });
}
