import { useCallback, useEffect, useRef, useState } from "react";
import {
  addRepoFolder,
  chooseFolder,
  cloneRepo,
  loadStartOptions,
  problemFrom,
  type StartOptions,
  startAgent,
  startInDesktop,
} from "../../lib/agents";
import type { Tool } from "../../lib/session";
import { ToolChoice } from "./ToolChoice";
import { placeFor, type Where, WhereChoice } from "./WhereChoice";

const button =
  "rounded-card border border-line px-2 py-1 text-small text-ink aria-disabled:cursor-wait aria-disabled:text-ink-faint";
const field =
  "w-full rounded-card border border-line bg-deck px-2 py-1 text-body text-ink placeholder:text-ink-faint";

/** Starts an agent in a repo or any other folder. */
export function StartPanel({
  onClose,
  onStarted,
}: {
  onClose: () => void;
  onStarted: (agent: string) => void;
}) {
  const [options, setOptions] = useState<StartOptions | null>(null);
  const [chosen, setChosen] = useState<Tool | null>(null);
  const [chosenWhere, setChosenWhere] = useState<Where>("deckhand");
  const [prompt, setPrompt] = useState("");
  const [typed, setTyped] = useState("");
  /** What is being done, or null. One thing at a time. */
  const [busy, setBusy] = useState<string | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const isGone = useRef(false);

  const load = useCallback(async () => {
    const found = await loadStartOptions();
    if (!isGone.current) setOptions(found);
  }, []);

  useEffect(() => {
    isGone.current = false;
    load().catch((error: unknown) => {
      if (!isGone.current) setProblem(problemFrom(error));
    });
    return () => {
      isGone.current = true;
    };
  }, [load]);

  const tool = chosen ?? options?.tools[0] ?? null;
  const desktops = options?.desktops ?? [];
  const where = placeFor(chosenWhere, tool, options);

  /** Stays open with the prompt when something fails. */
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

  async function startIn(folder: string) {
    if (tool === null) return;
    if (where === "desktop") {
      await startInDesktop({ tool, folder, prompt });
      onClose();
      return;
    }
    onStarted(await startAgent({ tool, folder, prompt }));
  }

  const isReady = options !== null && options.problem === null && tool !== null;
  const places = options?.places ?? [];

  return (
    <section
      aria-label="New agent"
      className="flex w-[30rem] max-w-full flex-col rounded-card border border-line bg-card shadow-xl"
    >
      <div className="flex items-center gap-2 border-b border-line px-3 py-2">
        <h2 className="text-title font-medium">New agent</h2>
        <span className="ml-auto text-small text-ink-soft">{busy}</span>
        <button
          type="button"
          aria-label="Close New agent"
          onClick={onClose}
          className="rounded-card px-1 text-body text-ink-soft"
        >
          ×
        </button>
      </div>

      <div className="flex min-h-0 flex-col gap-3 overflow-y-auto px-3 py-3">
        {(problem ?? options?.problem) && (
          <p role="alert" className="break-words text-small text-error">
            {problem ?? options?.problem}
          </p>
        )}
        {options === null && problem === null && (
          <p className="text-small text-ink-soft">Loading…</p>
        )}
        {isReady && (
          <>
            <ToolChoice
              tools={options.tools}
              value={tool}
              onChange={setChosen}
            />
            {desktops.includes(tool) && (
              <WhereChoice
                tool={tool}
                hasTerminal={options.terminals.includes(tool)}
                value={where}
                onChange={setChosenWhere}
              />
            )}
            <textarea
              aria-label="Prompt"
              placeholder="Prompt, or leave it empty"
              rows={3}
              value={prompt}
              onChange={({ target }) => setPrompt(target.value)}
              className={`${field} resize-y`}
            />

            {places.map((place) => (
              <section key={place.folder} aria-label={place.folder}>
                <h3 className="truncate text-small text-ink-soft">
                  {place.folder}
                </h3>
                {place.problem !== null && (
                  <p className="text-small text-error">{place.problem}</p>
                )}
                <ul className="mt-1 grid grid-cols-2 gap-1.5">
                  {place.repos.map((repo) => (
                    <li key={repo.path} className="min-w-0">
                      <button
                        type="button"
                        title={repo.path}
                        aria-disabled={busy !== null}
                        onClick={() =>
                          attempt("Starting…", () => startIn(repo.path))
                        }
                        className="w-full truncate rounded-card border border-line bg-raised px-2 py-1.5 text-left text-body text-ink"
                      >
                        {repo.name}
                      </button>
                    </li>
                  ))}
                </ul>
              </section>
            ))}

            {places.length === 0 ? (
              <p className="text-body">
                Which folder holds your repos? They will be listed here.
              </p>
            ) : (
              <form
                className="flex gap-2"
                onSubmit={(event) => {
                  event.preventDefault();
                  if (typed.trim() === "") return;
                  attempt("Cloning…", async () => {
                    const folder = await cloneRepo(typed);
                    setTyped("");
                    // It is there now, even if starting fails.
                    await load();
                    await startIn(folder);
                  });
                }}
              >
                <input
                  aria-label="Repo to clone"
                  placeholder="owner/name or GitHub address"
                  autoCapitalize="off"
                  autoCorrect="off"
                  spellCheck={false}
                  value={typed}
                  onChange={({ target }) => setTyped(target.value)}
                  className={`${field} min-w-0 flex-1`}
                />
                <button
                  type="submit"
                  aria-disabled={busy !== null}
                  className={`${button} shrink-0`}
                >
                  Clone and start
                </button>
              </form>
            )}

            <div className="flex flex-wrap gap-2">
              <button
                type="button"
                aria-disabled={busy !== null}
                onClick={() =>
                  attempt("", async () => {
                    if (await addRepoFolder()) await load();
                  })
                }
                className={button}
              >
                {places.length === 0
                  ? "Choose repos folder"
                  : "Add repos folder"}
              </button>
              <button
                type="button"
                aria-disabled={busy !== null}
                onClick={() =>
                  attempt("", async () => {
                    const folder = await chooseFolder();
                    if (folder !== null) await startIn(folder);
                  })
                }
                className={button}
              >
                Start in other folder
              </button>
            </div>
          </>
        )}
      </div>
    </section>
  );
}
