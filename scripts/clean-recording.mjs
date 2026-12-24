// Turns a folder of raw hook events into test data that is safe to publish.
// Keeps only the fields the reporter reads, and replaces every id, path and
// text. Usage: node scripts/clean-recording.mjs RAW_FOLDER OUTPUT.json
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const [, , folder, output] = process.argv;
if (!folder || !output) {
  console.error("usage: clean-recording.mjs RAW_FOLDER OUTPUT.json");
  process.exit(2);
}

/** Copied as they are: words from a fixed list, never the user's own. */
const words = [
  "hook_event_name",
  "model",
  "notification_type",
  "source",
  "reason",
  "error",
  "tool_name",
  "agent_type",
  "trigger",
  "status",
];
/** Replaced by a number. The same id keeps the same number. */
const ids = ["session_id", "prompt_id", "turn_id", "agent_id", "tool_use_id"];
const word = /^[\w.[\]-]{0,60}$/;

const known = new Map();
function numbered(kind, value) {
  const key = `${kind} ${value}`;
  if (!known.has(key)) {
    const count = [...known.keys()].filter((k) => k.startsWith(`${kind} `));
    known.set(key, `${kind}-${count.length + 1}`);
  }
  return known.get(key);
}

/** The same input stays the same, so requests still match their calls. */
function cleanInput({ description, sandbox_permissions, ...input }, isCodex) {
  // Codex adds these two only to the request, not to the call itself.
  const whole = isCodex || !description ? input : { ...input, description };
  const sorted = JSON.stringify(whole, Object.keys(whole).sort());
  const cleaned = { input: numbered("input", sorted) };
  if (isCodex && description) cleaned.description = "May I?";
  if (sandbox_permissions) cleaned.sandbox_permissions = sandbox_permissions;
  if (typeof input.file_path === "string") {
    const file = numbered("file", input.file_path);
    cleaned.file_path = `/Users/demo/project/${file}.txt`;
  }
  return cleaned;
}

function clean(input) {
  const cleaned = {};
  for (const key of words) {
    const value = input[key];
    if (typeof value !== "string") continue;
    // The error of a failed tool is free text. That of a failed turn is a word.
    if (key === "error" && input.hook_event_name !== "StopFailure") continue;
    if (!word.test(value)) throw new Error(`${key} is not a plain word`);
    cleaned[key] = value;
  }
  for (const key of ids) {
    if (input[key]) cleaned[key] = numbered(key.replace("_id", ""), input[key]);
  }
  cleaned.cwd = "/Users/demo/project";
  if (input.tool_input) {
    cleaned.tool_input = cleanInput(input.tool_input, "turn_id" in input);
  }
  if (typeof input.last_assistant_message === "string") {
    const asks = input.last_assistant_message.trim().endsWith("?");
    cleaned.last_assistant_message = asks ? "Shall I go on?" : "Done.";
  }
  if (input.background_tasks) {
    cleaned.background_tasks = input.background_tasks.map(({ status }) => ({
      status,
    }));
  }
  return cleaned;
}

const raw = readdirSync(folder)
  .filter((name) => name.endsWith(".json"))
  .map((name) => JSON.parse(readFileSync(join(folder, name), "utf8")))
  .sort((a, b) => a.at_us - b.at_us);
if (raw.length === 0) throw new Error("there are no events in that folder");

/** Codex reports each answer of the model. Only failed ones mean something. */
const matters = ({ input }) =>
  input.hook_event_name !== "PostModelRequest" || input.status === "failed";

const events = raw.filter(matters).map(({ at_us, entrypoint, input }) => ({
  ms: Math.round((at_us - raw[0].at_us) / 1000),
  entrypoint,
  input: clean(input),
}));
writeFileSync(output, `${JSON.stringify(events, null, 2)}\n`);
