import { invoke } from "@tauri-apps/api/core";
import { z } from "zod";

const terminalSchema = z.object({
  id: z.enum(["ghostty", "terminal", "iterm", "custom"]),
  name: z.string(),
});
export type OutsideTerminal = z.infer<typeof terminalSchema>;

/** What happened after a click on the button that goes to a session. */
const wentSchema = z.discriminatedUnion("kind", [
  z.object({ kind: z.literal("there") }),
  /** Only the app came forward. */
  z.object({ kind: z.literal("near"), message: z.string() }),
  /** macOS is about to ask whether Deckhand may control this app. */
  z.object({ kind: z.literal("explain"), app: z.string() }),
  z.object({
    kind: z.literal("choose"),
    terminals: z.array(terminalSchema),
    problem: z.string().nullable(),
  }),
]);
export type Went = z.infer<typeof wentSchema>;

/** `mayAsk` once the user knows that macOS will ask. Rejects like `agents.ts`. */
export async function goToSession(
  card: string,
  mayAsk: boolean,
): Promise<Went> {
  return wentSchema.parse(await invoke("go_to_session", { card, mayAsk }));
}

/** Opens an agent in a new window, or goes to the one it already has. */
export async function popOut(open: {
  agent: string;
  /** Null for the usual one. */
  terminal: OutsideTerminal["id"] | null;
  /** Makes it the usual one. */
  remember: boolean;
  mayAsk: boolean;
}): Promise<Went> {
  return wentSchema.parse(await invoke("pop_out", open));
}

export async function loadTerminals(): Promise<OutsideTerminal[]> {
  return z.array(terminalSchema).parse(await invoke("get_terminals"));
}
