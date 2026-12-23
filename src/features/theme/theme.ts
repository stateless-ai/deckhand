import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { z } from "zod";

const themeSchema = z.enum(["system", "light", "dark"]);
export type Theme = z.infer<typeof themeSchema>;

// Moves to the config file when Settings arrives in slice 12.
const KEY = "theme";

/** The saved choice. Anything missing or unknown means "follow the Mac". */
export function loadTheme(): Theme {
  return themeSchema.catch("system").parse(localStorage.getItem(KEY));
}

export function saveTheme(theme: Theme): void {
  localStorage.setItem(KEY, theme);
}

/** Colors the page and, inside the app, the window's title bar. */
export function applyTheme(theme: Theme): void {
  document.documentElement.dataset.theme = theme;
  if (!isTauri()) return;
  getCurrentWindow()
    .setTheme(theme === "system" ? null : theme)
    .catch((error: unknown) => {
      // The page is already right. Only the title bar keeps its old color.
      console.error("Could not change the title bar color", error);
    });
}
