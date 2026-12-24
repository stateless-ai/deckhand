import { Channel, invoke } from "@tauri-apps/api/core";
import { z } from "zod";
import type { WorkRow } from "./my-work";
import { type Tool, toolSchema } from "./session";

const placeSchema = z.object({
  /** As the user wrote it in the settings. */
  folder: z.string(),
  problem: z.string().nullable(),
  repos: z.array(z.object({ name: z.string(), path: z.string() })),
});

const optionsSchema = z.object({
  tools: z.array(toolSchema),
  /** Why nothing can be started. */
  problem: z.string().nullable(),
  /** Those whose desktop app is here, where a session can start instead. */
  desktops: z.array(toolSchema),
  /** Those that can start in Deckhand. */
  terminals: z.array(toolSchema),
  places: z.array(placeSchema),
});
export type StartOptions = z.infer<typeof optionsSchema>;

const formSchema = z.object({
  tools: z.array(toolSchema),
  problem: z.string().nullable(),
  desktops: z.array(toolSchema),
  terminals: z.array(toolSchema),
  /** Null when the repo is not on this Mac. */
  folder: z.string().nullable(),
  hasRepoFolder: z.boolean(),
  branch: z.string(),
  prompt: z.string(),
  conversations: z.array(
    z.object({
      tool: toolSchema,
      id: z.string(),
      title: z.string(),
      updatedAt: z.number().int().nonnegative(),
    }),
  ),
});
export type StartForm = z.infer<typeof formSchema>;

/** The id of the card an agent gets. */
export function cardOf(agent: string): string {
  return `agent-${agent}`;
}

/** What went wrong, in words the user can read. */
export function problemFrom(error: unknown): string {
  if (typeof error === "string") return error;
  console.error("An agent's command failed", error);
  return "Something went wrong in the app";
}

/** Rejects with something for `problemFrom`, like everything below. */
export async function loadStartOptions(): Promise<StartOptions> {
  return optionsSchema.parse(await invoke("get_start_options"));
}

export async function chooseFolder(): Promise<string | null> {
  return z
    .string()
    .nullable()
    .parse(await invoke("choose_folder"));
}

/** False when the user chose none. */
export async function addRepoFolder(): Promise<boolean> {
  return z.boolean().parse(await invoke("add_repo_folder"));
}

/** Returns the folder it is in. */
export async function cloneRepo(typed: string): Promise<string> {
  return z.string().parse(await invoke("clone_repo", { typed }));
}

/** Returns the agent's id. */
export async function startAgent(start: {
  tool: Tool;
  folder: string;
  prompt: string;
}): Promise<string> {
  return z.string().parse(await invoke("start_agent", start));
}

function itemOf({ repo, number, title, url, branch }: WorkRow) {
  return { repo, number, title, url, branch };
}

export async function loadStartForm(row: WorkRow): Promise<StartForm> {
  return formSchema.parse(
    await invoke("get_start_form", { item: itemOf(row) }),
  );
}

export async function startOnItem(
  row: WorkRow,
  start: {
    tool: Tool;
    branch: string;
    prompt: string;
    /** An earlier one to go on with. */
    conversation: string | null;
  },
): Promise<string> {
  const item = itemOf(row);
  return z.string().parse(await invoke("start_on_item", { item, ...start }));
}

/** Opens the desktop app of the tool with the prompt filled in. The user sends it there. */
export async function startInDesktop(start: {
  tool: Tool;
  folder: string;
  prompt: string;
}): Promise<void> {
  await invoke("start_in_desktop", start);
}

export async function startItemInDesktop(
  row: WorkRow,
  start: { tool: Tool; branch: string; prompt: string },
): Promise<void> {
  await invoke("start_item_in_desktop", { item: itemOf(row), ...start });
}

export async function quitAgent(agent: string): Promise<void> {
  await invoke("quit_agent", { agent });
}

/**
 * Shows an agent's terminal. `onOutput` gets its screen, and no bytes at all
 * once the terminal is gone. Returns the view, for the functions below.
 */
export async function openTerminal(
  agent: string,
  size: { columns: number; rows: number },
  onOutput: (bytes: Uint8Array) => void,
): Promise<number> {
  const output = new Channel<ArrayBuffer>();
  output.onmessage = (bytes) => onOutput(new Uint8Array(bytes));
  const view = await invoke("open_terminal", { agent, ...size, output });
  return z.number().int().parse(view);
}

export async function writeTerminal(view: number, text: string) {
  await invoke("write_terminal", { view, text });
}

export async function resizeTerminal(
  view: number,
  size: { columns: number; rows: number },
) {
  await invoke("resize_terminal", { view, ...size });
}

export async function closeTerminal(view: number) {
  await invoke("close_terminal", { view });
}
