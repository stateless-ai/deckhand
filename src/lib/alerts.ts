import { listen } from "@tauri-apps/api/event";
import { z } from "zod";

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
