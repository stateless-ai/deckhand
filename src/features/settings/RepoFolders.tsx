import { useCallback, useEffect, useRef, useState } from "react";
import { addRepoFolder, problemFrom } from "../../lib/agents";
import {
  loadRepoFolders,
  type RepoFolder,
  removeRepoFolder,
} from "../../lib/settings";
import { FolderList } from "./FolderList";
import { useSaving } from "./use-saving";

/** The folders that hold repos, with what is in them now. */
export function RepoFolders({
  folders,
}: {
  /** As they are in the settings. */
  folders: readonly string[];
}) {
  const [counted, setCounted] = useState<RepoFolder[] | null>(null);
  const [isBusy, setIsBusy] = useState(false);
  const { save, said } = useSaving();
  const last = useRef(0);

  const load = useCallback(async () => {
    last.current += 1;
    const mine = last.current;
    const found = await loadRepoFolders();
    if (mine === last.current) setCounted(found);
  }, []);

  const [problem, setProblem] = useState<string | null>(null);
  const key = folders.join("\n");
  // biome-ignore lint/correctness/useExhaustiveDependencies: again when they change
  useEffect(() => {
    load().then(
      () => setProblem(null),
      (error: unknown) => setProblem(problemFrom(error)),
    );
    return () => {
      last.current += 1;
    };
  }, [load, key]);

  async function attempt(work: () => Promise<void>) {
    setIsBusy(true);
    await save(work);
    setIsBusy(false);
  }

  async function add() {
    setIsBusy(true);
    try {
      // Nothing is saved, and nothing said, when no folder was chosen.
      if (await addRepoFolder()) await save(load);
    } catch (error) {
      await save(() => Promise.reject(error));
    }
    setIsBusy(false);
  }

  return (
    <div className="flex flex-col gap-1">
      {counted === null ? (
        <p className="text-ink-soft text-small">{problem ?? "Looking…"}</p>
      ) : (
        <FolderList
          folders={counted}
          isBusy={isBusy}
          onAdd={add}
          onRemove={(folder) =>
            attempt(async () => {
              await removeRepoFolder(folder);
              await load();
            })
          }
        />
      )}
      {said}
    </div>
  );
}
