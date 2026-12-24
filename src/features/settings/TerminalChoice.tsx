import { useEffect, useId, useState } from "react";
import { problemFrom } from "../../lib/agents";
import { loadTerminals, type OutsideTerminal } from "../../lib/places";
import type { Settings } from "../../lib/settings";
import { TextSetting } from "./TextSetting";
import { useSaving } from "./use-saving";
import type { Change } from "./use-settings";
import { orNull } from "./values";

const options: readonly {
  value: NonNullable<Settings["terminal"]>;
  label: string;
}[] = [
  { value: "ghostty", label: "Ghostty" },
  { value: "terminal", label: "Terminal" },
  { value: "iterm", label: "iTerm" },
  { value: "custom", label: "Custom command" },
];

/** Where agents open outside Deckhand. */
export function TerminalChoice({
  settings,
  change,
}: {
  settings: Pick<Settings, "terminal" | "terminalCommand">;
  change: Change;
}) {
  const { terminal, terminalCommand } = settings;
  const id = useId();
  const [terminals, setTerminals] = useState<OutsideTerminal[] | null>(null);
  /** Chosen in the list, but there is no command yet. */
  const [wantsCustom, setWantsCustom] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const { save, said } = useSaving();

  useEffect(() => {
    let isGone = false;
    loadTerminals().then(
      (found) => {
        if (isGone) return;
        setTerminals(found);
        setProblem(null);
      },
      (error: unknown) => {
        if (!isGone) setProblem(problemFrom(error));
      },
    );
    return () => {
      isGone = true;
    };
  }, []);

  const shown = wantsCustom ? "custom" : terminal;

  function choose(next: NonNullable<Settings["terminal"]>) {
    const isIncomplete = next === "custom" && terminalCommand === null;
    setWantsCustom(isIncomplete);
    if (!isIncomplete) void save(() => change("terminal", next));
  }

  async function saveCommand(text: string) {
    const command = orNull(text);
    await change("terminalCommand", command);
    if (!wantsCustom || command === null) return;
    await change("terminal", "custom");
    setWantsCustom(false);
  }

  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-col items-start gap-1">
        <div className="flex flex-wrap items-baseline gap-x-2">
          <label htmlFor={id} className="text-body">
            Agents open in
          </label>
          {said}
        </div>
        <select
          id={id}
          value={shown ?? ""}
          onChange={({ target }) => {
            const next = options.find(({ value }) => value === target.value);
            if (next) choose(next.value);
          }}
          className="rounded-card border border-line bg-deck px-2 py-1 text-body text-ink"
        >
          {shown === null && (
            <option value="" disabled>
              Choose a terminal
            </option>
          )}
          {options.map(({ value, label }) => {
            const isMissing =
              value !== "custom" &&
              terminals !== null &&
              !terminals.some((one) => one.id === value);
            return (
              <option key={value} value={value} disabled={isMissing}>
                {isMissing ? `${label} (not installed)` : label}
              </option>
            );
          })}
        </select>
        {problem !== null && (
          <p role="alert" className="text-error text-small">
            {problem}
          </p>
        )}
      </div>

      {shown === "custom" && (
        <TextSetting
          label="Custom command"
          value={terminalCommand ?? ""}
          placeholder="wezterm start -- {command}"
          hint="It opens a window of your terminal. {command} stands for the agent."
          onSave={saveCommand}
        />
      )}
    </div>
  );
}
