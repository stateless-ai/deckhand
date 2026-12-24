import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { z } from "zod";

/** Whether macOS has not yet asked the user about alerts. */
export async function canTurnOnAlerts(): Promise<boolean> {
  return z.boolean().parse(await invoke("can_turn_on_alerts"));
}

/** Lets macOS ask, and waits for the answer. Rejects when it did not ask. */
export async function turnOnAlerts(): Promise<void> {
  await invoke("turn_on_alerts");
}

/**
 * Calls onShow with a session when the user clicked its alert, until the
 * returned function is called.
 */
export function watchClickedAlerts(
  onShow: (session: string) => void,
  onError: (error: unknown) => void,
): () => void {
  let stopped = false;
  const listening = listen("show-card", ({ payload }) => {
    const session = z.string().safeParse(payload);
    if (stopped) return;
    if (session.success) onShow(session.data);
    else onError(session.error);
  });
  listening.catch(onError);
  return () => {
    stopped = true;
    listening
      .then((stopListening) => stopListening())
      // Already reported above: listening never started.
      .catch(() => {});
  };
}
