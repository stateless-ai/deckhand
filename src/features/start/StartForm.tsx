import { useCallback, useEffect, useId, useRef, useState } from "react";
import {
  addRepoFolder,
  cloneRepo,
  loadStartForm,
  problemFrom,
  type StartForm as StartFormData,
  startItemInDesktop,
  startOnItem,
} from "../../lib/agents";
import { formatWait } from "../../lib/format";
import type { WorkRow } from "../../lib/my-work";
import type { Tool } from "../../lib/session";
import { useNow } from "../../lib/use-now";
import { ToolChoice } from "./ToolChoice";
import { placeFor, type Where, WhereChoice } from "./WhereChoice";

const button = "rounded-card border border-line px-2 py-1 text-small text-ink";
const field =
  "w-full rounded-card border border-line bg-deck px-2 py-1 text-body text-ink";

function Ago({ at }: { at: number }) {
  return <>{useNow((now) => formatWait(now - at))} ago</>;
}

/** Starts an agent on a pull request or an issue. */
export function StartForm({
  row,
  onCancel,
  onStarted,
}: {
  row: WorkRow;
  onCancel: () => void;
  onStarted: (agent: string) => void;
}) {
  const [form, setForm] = useState<StartFormData | null>(null);
  const [chosen, setChosen] = useState<Tool | null>(null);
  const [chosenWhere, setChosenWhere] = useState<Where>("deckhand");
  const [prompt, setPrompt] = useState("");
  const [branch, setBranch] = useState("");
  const [conversation, setConversation] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const isGone = useRef(false);
  const group = useId();

  const load = useCallback(async () => {
    const found = await loadStartForm(row);
    if (isGone.current) return;
    setForm(found);
    setPrompt(found.prompt);
    setBranch(found.branch);
  }, [row]);

  // Once: the row is new with every refresh of the list, but the same item.
  const first = useRef(load);
  useEffect(() => {
    isGone.current = false;
    first.current().catch((error: unknown) => {
      if (!isGone.current) setProblem(problemFrom(error));
    });
    return () => {
      isGone.current = true;
    };
  }, []);

  async function attempt(what: string, work: () => Promise<void>) {
    if (busy !== null) return;
    setBusy(what);
    setProblem(null);
    try {
      await work();
    } catch (error) {
      if (!isGone.current) setProblem(problemFrom(error));
    } finally {
      if (!isGone.current) setBusy(null);
    }
  }

  const tool = chosen ?? form?.tools[0] ?? null;
  const desktops = form?.desktops ?? [];
  const where = placeFor(chosenWhere, tool, form);
  const isIssue = row.branch === null;
  // The desktop apps only get new ones.
  const earlier =
    where === "deckhand"
      ? (form?.conversations ?? []).filter((one) => one.tool === tool)
      : [];
  const resumed = earlier.some(({ id }) => id === conversation)
    ? conversation
    : null;
  const shown = problem ?? form?.problem ?? null;

  return (
    <div className="mt-1 flex flex-col gap-2 rounded-card border border-line p-2">
      {shown !== null && (
        <p role="alert" className="break-words text-small text-error">
          {shown}
        </p>
      )}
      {form === null && problem === null && (
        <p className="text-small text-ink-soft">Loading…</p>
      )}

      {form !== null && form.problem === null && form.folder === null && (
        <p className="text-small">
          {row.repo} is not on this Mac
          {form.hasRepoFolder
            ? "."
            : ", or Deckhand does not know where. Which folder holds your repos?"}
        </p>
      )}

      {form !== null &&
        form.problem === null &&
        form.folder !== null &&
        tool !== null && (
          <>
            <ToolChoice tools={form.tools} value={tool} onChange={setChosen} />
            {desktops.includes(tool) && (
              <WhereChoice
                tool={tool}
                hasTerminal={form.terminals.includes(tool)}
                value={where}
                onChange={setChosenWhere}
              />
            )}
            {earlier.length > 0 && (
              <fieldset className="flex max-h-40 flex-col gap-1 overflow-y-auto text-small">
                <legend className="text-ink-soft">Conversation</legend>
                <label className="flex items-center gap-2">
                  <input
                    type="radio"
                    name={group}
                    checked={resumed === null}
                    onChange={() => setConversation(null)}
                  />
                  New conversation
                </label>
                {earlier.map(({ id, title, updatedAt }) => (
                  <label key={id} className="flex min-w-0 items-center gap-2">
                    <input
                      type="radio"
                      name={group}
                      checked={resumed === id}
                      onChange={() => setConversation(id)}
                    />
                    <span className="min-w-0 truncate" dir="auto">
                      {title}
                    </span>
                    <span className="ml-auto shrink-0 text-ink-soft">
                      <Ago at={updatedAt} />
                    </span>
                  </label>
                ))}
              </fieldset>
            )}
            {isIssue && (
              <>
                <label className="text-small text-ink-soft">
                  Branch
                  <input
                    autoCapitalize="off"
                    autoCorrect="off"
                    spellCheck={false}
                    value={branch}
                    onChange={({ target }) => setBranch(target.value)}
                    className={field}
                  />
                </label>
                <label className="flex items-center gap-2 text-small">
                  <input
                    type="checkbox"
                    checked={prompt === form.prompt}
                    onChange={({ target }) =>
                      setPrompt(target.checked ? form.prompt : "")
                    }
                  />
                  Implement this issue
                </label>
              </>
            )}
            {resumed === null && (
              <textarea
                aria-label="Prompt"
                placeholder="Prompt, or leave it empty"
                rows={3}
                value={prompt}
                onChange={({ target }) => setPrompt(target.value)}
                className={`${field} resize-y`}
              />
            )}
          </>
        )}

      <div className="flex items-center gap-2">
        {form !== null && form.problem === null && (
          <button
            type="button"
            aria-disabled={busy !== null}
            onClick={() => {
              if (form.folder !== null && tool !== null) {
                attempt("Starting…", async () => {
                  if (where === "desktop") {
                    await startItemInDesktop(row, { tool, branch, prompt });
                    onCancel();
                    return;
                  }
                  const start = { tool, branch, prompt, conversation: resumed };
                  onStarted(await startOnItem(row, start));
                });
              } else if (form.hasRepoFolder) {
                attempt("Cloning…", async () => {
                  await cloneRepo(row.repo);
                  await load();
                });
              } else {
                attempt("", async () => {
                  if (await addRepoFolder()) await load();
                });
              }
            }}
            className={`${button} bg-raised`}
          >
            {form.folder !== null
              ? "Start"
              : form.hasRepoFolder
                ? "Clone it"
                : "Choose repos folder"}
          </button>
        )}
        <button type="button" onClick={onCancel} className={button}>
          Cancel
        </button>
        <span className="text-small text-ink-soft">{busy}</span>
      </div>
    </div>
  );
}
