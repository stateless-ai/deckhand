import { isTauri } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";

/** Opens a link from a terminal, which may also be http. Others do nothing. */
export function openWebLink(url: string): void {
  if (!URL.canParse(url) || !/^https?:$/.test(new URL(url).protocol)) return;
  openUrl(url).catch((error: unknown) => {
    console.error("A link was not opened", error);
  });
}

/** Opens an https link in the user's browser. Rejects anything else. */
export async function openLink(url: string): Promise<void> {
  if (new URL(url).protocol !== "https:") {
    throw new Error("Only https links can be opened");
  }
  if (isTauri()) await openUrl(url);
  else window.open(url, "_blank", "noopener,noreferrer");
}
