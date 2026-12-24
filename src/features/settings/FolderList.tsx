import type { RepoFolder } from "../../lib/settings";

const buttonClass =
  "rounded-card border border-line px-2 py-1 text-small text-ink aria-disabled:cursor-wait aria-disabled:text-ink-faint";

function countText(count: number): string {
  if (count === 0) return "no repos";
  if (count === 1) return "1 repo";
  return `${count} repos`;
}

export function FolderList(props: {
  folders: RepoFolder[];
  /** Something is being saved. */
  isBusy: boolean;
  onAdd: () => void;
  onRemove: (folder: string) => void;
}) {
  const { folders, isBusy, onAdd, onRemove } = props;
  return (
    <div className="flex flex-col gap-2">
      {folders.length === 0 ? (
        <p className="text-body">Which folder holds your repos?</p>
      ) : (
        <ul className="flex flex-col gap-1">
          {folders.map((f) => (
            <li key={f.folder} className="flex items-baseline gap-2">
              <span className="min-w-0 break-all text-body">{f.folder}</span>
              <span
                className={
                  f.problem === null
                    ? "shrink-0 text-small text-ink-soft"
                    : "shrink-0 text-small text-error"
                }
              >
                {f.problem ?? countText(f.count)}
              </span>
              <button
                type="button"
                aria-disabled={isBusy}
                aria-label={`Remove ${f.folder}`}
                className={`${buttonClass} ml-auto shrink-0`}
                onClick={() => {
                  if (isBusy) return;
                  onRemove(f.folder);
                }}
              >
                Remove
              </button>
            </li>
          ))}
        </ul>
      )}
      <button
        type="button"
        aria-disabled={isBusy}
        className={`${buttonClass} self-start`}
        onClick={() => {
          if (isBusy) return;
          onAdd();
        }}
      >
        {folders.length === 0 ? "Choose a folder" : "Add a folder"}
      </button>
    </div>
  );
}
