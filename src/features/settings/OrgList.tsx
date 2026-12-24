import { useState } from "react";

const buttonClass =
  "rounded-card border border-line px-2 py-1 text-small text-ink aria-disabled:cursor-wait aria-disabled:text-ink-faint";

const inputClass =
  "min-w-0 flex-1 rounded-card border border-line bg-deck px-2 py-1 text-body text-ink placeholder:text-ink-faint";

export function OrgList({
  orgs,
  isBusy,
  onAdd,
  onRemove,
}: {
  orgs: readonly string[];
  /** Something is being saved. */
  isBusy: boolean;
  onAdd: (org: string) => void;
  onRemove: (org: string) => void;
}) {
  const [text, setText] = useState("");

  return (
    <div className="flex flex-col gap-2">
      {orgs.length > 0 && (
        <ul className="flex flex-col gap-1">
          {orgs.map((org) => (
            <li key={org} className="flex items-baseline gap-2">
              <span className="min-w-0 break-all text-body">{org}</span>
              <button
                type="button"
                aria-disabled={isBusy}
                aria-label={`Remove ${org}`}
                className={`${buttonClass} ml-auto shrink-0`}
                onClick={() => {
                  if (isBusy) return;
                  onRemove(org);
                }}
              >
                Remove
              </button>
            </li>
          ))}
        </ul>
      )}
      <form
        className="flex items-center gap-2"
        onSubmit={(event) => {
          event.preventDefault();
          if (isBusy) return;
          const org = text.trim();
          if (org === "") return;
          if (orgs.some((o) => o.toLowerCase() === org.toLowerCase())) {
            setText("");
            return;
          }
          onAdd(org);
          setText("");
        }}
      >
        <input
          type="text"
          aria-label="GitHub org"
          placeholder="some-org"
          value={text}
          onChange={(event) => setText(event.target.value)}
          autoCapitalize="off"
          autoCorrect="off"
          spellCheck={false}
          className={inputClass}
        />
        <button type="submit" aria-disabled={isBusy} className={buttonClass}>
          Add
        </button>
      </form>
    </div>
  );
}
