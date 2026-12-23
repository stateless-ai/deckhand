import { isTauri } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";

/** Opens an https link in the user's browser. Rejects anything else. */
export async function openLink(url: string): Promise<void> {
  if (new URL(url).protocol !== "https:") {
    throw new Error("Only https links can be opened");
  }
  if (isTauri()) await openUrl(url);
  else window.open(url, "_blank", "noopener,noreferrer");
}
