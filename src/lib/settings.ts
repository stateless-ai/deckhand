import { Channel, invoke } from "@tauri-apps/api/core";
import { z } from "zod";

export const themeSchema = z.enum(["system", "light", "dark"]);
export type Theme = z.infer<typeof themeSchema>;

export const columnsSchema = z.union([
  z.literal(2),
  z.literal(3),
  z.literal(4),
]);
export type ColumnCount = z.infer<typeof columnsSchema>;

/** Each agent, in a terminal and as a desktop app. */
export const agentNameSchema = z.enum([
  "claude",
  "claudeDesktop",
  "codex",
  "codexDesktop",
]);
export type AgentName = z.infer<typeof agentNameSchema>;

const settingsSchema = z.object({
  theme: themeSchema,
  columns: columnsSchema,
  /** The agents the user has. Only these are offered for a new one. */
  agents: z.array(agentNameSchema),
  repoFolders: z.array(z.string()),
  /** Where a repo is looked for when only its name is typed. */
  githubOrgs: z.array(z.string()),
  issuePrompt: z.string(),
  pullRequestPrompt: z.string(),
  terminal: z.enum(["ghostty", "terminal", "iterm", "custom"]).nullable(),
  terminalCommand: z.string().nullable(),
  /** The app that opens files, as macOS names it. Null is the Mac's choice. */
  openFilesWith: z.string().nullable(),
});
export type Settings = z.infer<typeof settingsSchema>;

const stateSchema = z.object({
  settings: settingsSchema,
  /** Why the file cannot be used. Nothing can be changed until it is right. */
  problem: z.string().nullable(),
});
export type SettingsState = z.infer<typeof stateSchema>;

const folderSchema = z.object({
  /** As it is written in the settings. */
  folder: z.string(),
  /** How many repos are in it. */
  count: z.number().int().nonnegative(),
  problem: z.string().nullable(),
});
export type RepoFolder = z.infer<typeof folderSchema>;

const toolSchema = z.object({
  id: z.enum([...agentNameSchema.options, "tmux", "git", "gh"]),
  isFound: z.boolean(),
  /** Its path or version, or the account it is signed in to. */
  about: z.string().nullable(),
  /** What is not right yet, in a whole sentence. */
  note: z.string().nullable(),
  /** What to type in a terminal to correct that. */
  command: z.string().nullable(),
  /** Missing, and Deckhand can install it. */
  canInstall: z.boolean(),
});
export type InstalledTool = z.infer<typeof toolSchema>;

/** Calls onState now and after every change, until the returned function is
 * called. */
function watch<State>(
  command: string,
  schema: z.ZodType<State>,
  onState: (state: State) => void,
  onError: (error: unknown) => void,
): () => void {
  let stopped = false;
  const output = new Channel<unknown>();
  output.onmessage = (payload) => {
    if (stopped) return;
    const state = schema.safeParse(payload);
    if (state.success) onState(state.data);
    else onError(state.error);
  };
  invoke(command, { output }).catch((error: unknown) => {
    if (!stopped) onError(error);
  });
  return () => {
    stopped = true;
  };
}

/** Follows the settings, also when the file is changed by hand. */
export function watchSettings(
  onState: (state: SettingsState) => void,
  onError: (error: unknown) => void,
): () => void {
  return watch("watch_settings", stateSchema, onState, onError);
}

/** Saves one setting. Rejects with the reason when it cannot be used. */
export async function changeSetting<Key extends keyof Settings>(
  key: Key,
  value: Settings[Key],
): Promise<void> {
  await invoke("change_setting", { key, value });
}

export async function loadRepoFolders(): Promise<RepoFolder[]> {
  return z.array(folderSchema).parse(await invoke("get_repo_folders"));
}

export async function removeRepoFolder(folder: string): Promise<void> {
  await invoke("remove_repo_folder", { folder });
}

const installSchema = z.object({
  /** Null when it is not being installed. */
  installing: z
    .object({
      step: z.enum(["waiting", "preparing", "downloading", "installing"]),
      /** How much was downloaded, as far as it is known. */
      megabytes: z.number().nullable(),
    })
    .nullable(),
  /** Why it was not installed. */
  problem: z.string().nullable(),
});

const toolsSchema = z.object({
  /** The agents on this Mac. Null until they were looked for. */
  agents: z.array(agentNameSchema).nullable(),
  /** More about each tool. It comes a little later. */
  tools: z.array(toolSchema).nullable(),
  isLooking: z.boolean(),
  /** How installing goes, by the id of the tool. */
  installs: z.record(z.string(), installSchema),
});
export type ToolsState = z.infer<typeof toolsSchema>;

/** Follows what is on this Mac and what is being installed, in any window. It
 * is looked for again at the start. */
export function watchTools(
  onState: (state: ToolsState) => void,
  onError: (error: unknown) => void,
): () => void {
  return watch("watch_tools", toolsSchema, onState, onError);
}

export async function lookForTools(): Promise<void> {
  await invoke("look_for_tools");
}

/** Installs those that are missing, one after another. How it goes comes from
 * watchTools. */
export async function installTools(
  tools: readonly InstalledTool["id"][],
): Promise<void> {
  await invoke("install_tools", { tools });
}

export async function openSettings(): Promise<void> {
  await invoke("open_settings");
}

const fileAppSchema = z.object({
  /** How macOS names it, such as com.example.editor. */
  id: z.string(),
  name: z.string(),
});
export type FileApp = z.infer<typeof fileAppSchema>;

/** The apps on this Mac that can open the settings file. */
export async function loadFileApps(): Promise<FileApp[]> {
  return z.array(fileAppSchema).parse(await invoke("get_file_apps"));
}

export async function openSettingsFile(): Promise<void> {
  await invoke("open_settings_file");
}

/** Shows the first steps in the window with the cards. */
export async function showSetup(): Promise<void> {
  await invoke("show_setup");
}

/** Remembers that the first steps are done or were skipped. */
export async function finishSetup(): Promise<void> {
  await invoke("finish_setup");
}

/** Lets macOS ask whether Deckhand may send alerts. It asks only once. */
export async function askForAlerts(): Promise<void> {
  await invoke("ask_for_alerts");
}

/** The page kept the look by itself before the settings held it. */
export async function takeOverTheme(): Promise<void> {
  const KEY = "theme";
  const old = localStorage.getItem(KEY);
  if (old === null) return;
  const theme = themeSchema.safeParse(old);
  if (theme.success) await invoke("adopt_theme", { theme: theme.data });
  localStorage.removeItem(KEY);
}
