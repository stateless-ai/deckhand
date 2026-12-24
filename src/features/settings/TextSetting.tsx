import { type ReactNode, useEffect, useId, useRef, useState } from "react";
import { useSaving } from "./use-saving";

/** Long enough to go on typing. */
const PAUSE = 800;

const field =
  "rounded-card border border-line bg-deck px-2 py-1 text-body text-ink placeholder:text-ink-faint disabled:text-ink-faint";

/**
 * A field that saves when it is left or after a short pause. What cannot be
 * used stays in the field with the reason, and the old value stays in use.
 */
export function TextSetting({
  label,
  hint,
  value,
  onSave,
  rows = 1,
  isShort = false,
  placeholder,
}: {
  label: string;
  hint?: ReactNode;
  value: string;
  onSave: (text: string) => Promise<void>;
  rows?: number;
  /** For a number. */
  isShort?: boolean;
  placeholder?: string;
}) {
  const id = useId();
  /** What was typed, until it is saved and the field is left. */
  const [draft, setDraft] = useState<string | null>(null);
  const { save, problem, forget, said } = useSaving();
  const timer = useRef<number | undefined>(undefined);
  /** Typed, and not given to onSave yet. */
  const unsaved = useRef<string | null>(null);
  const isInside = useRef(false);
  const hasFailed = useRef(false);
  const saveNow = useRef(async () => true);

  saveNow.current = async () => {
    window.clearTimeout(timer.current);
    const text = unsaved.current;
    if (text === null) return !hasFailed.current;
    unsaved.current = null;
    const isSaved = await save(() => onSave(text));
    hasFailed.current = !isSaved;
    return isSaved;
  };

  // It can go away while someone types.
  useEffect(() => () => void saveNow.current(), []);

  // A change made elsewhere is newer than what could not be saved here.
  // biome-ignore lint/correctness/useExhaustiveDependencies: only for a new value
  useEffect(() => {
    if (isInside.current || unsaved.current !== null) return;
    setDraft(null);
    if (!hasFailed.current) return;
    hasFailed.current = false;
    forget();
  }, [value]);

  async function leave() {
    isInside.current = false;
    const isSaved = await saveNow.current();
    const isStillThere = isInside.current || unsaved.current !== null;
    if (isSaved && !isStillThere) setDraft(null);
  }

  const input = {
    id,
    value: draft ?? value,
    placeholder,
    autoCapitalize: "off",
    autoCorrect: "off",
    spellCheck: false,
    "aria-invalid": problem !== null,
    "aria-describedby": hint === undefined ? undefined : `${id}-hint`,
    onFocus: () => {
      isInside.current = true;
    },
    onBlur: leave,
    onChange: ({ target }: { target: { value: string } }) => {
      setDraft(target.value);
      unsaved.current = target.value;
      window.clearTimeout(timer.current);
      timer.current = window.setTimeout(() => saveNow.current(), PAUSE);
    },
  };

  return (
    <div className="flex flex-col gap-1">
      <div className="flex flex-wrap items-baseline gap-x-2">
        <label htmlFor={id} className="text-body">
          {label}
        </label>
        {said}
      </div>
      {rows > 1 ? (
        <textarea {...input} rows={rows} className={`${field} resize-y`} />
      ) : (
        <input
          {...input}
          inputMode={isShort ? "numeric" : undefined}
          className={`${field} ${isShort ? "w-20" : "w-full"}`}
        />
      )}
      {hint !== undefined && (
        <p id={`${id}-hint`} className="text-ink-soft text-small">
          {hint}
        </p>
      )}
    </div>
  );
}
