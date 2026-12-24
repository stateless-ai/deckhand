import { useEffect, useId, useState } from "react";
import { problemFrom } from "../../lib/agents";
import { loadTerminals, type OutsideTerminal } from "../../lib/places";
import { type Settings, tryTerminal } from "../../lib/settings";
import { button } from "./look";
import { TextSetting } from "./TextSetting";
import { useSaving } from "./use-saving";
import type { Change } from "./use-settings";
import { orNull } from "./values";

type Trial =
  | { kind: "running" | "opened" }
  | { kind: "asks"; app: string }
  | { kind: "problem"; text: string };

/** Where agents open outside Deckhand, with a way to try it. */
export function TerminalChoice({
  settings,
  change,
}: {
  settings: Pick<Settings, "terminal" | "terminalCommand">;
  change: Change;
}) {
  const { terminal, terminalCommand } = settings;
  const name = useId();
  const [terminals, setTerminals] = useState<OutsideTerminal[]>([]);
  const [problem, setProblem] = useState<string | null>(null);
  const [trial, setTrial] = useState<Trial | null>(null);
  const { save, said } = useSaving();

  // The command of one's own is in the list as soon as there is one.
  // biome-ignore lint/correctness/useExhaustiveDependencies: see above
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
  }, [terminalCommand]);

  const chosen = terminals.find(({ id }) => id === terminal);

  async function attempt(mayAsk: boolean) {
    if (chosen === undefined || trial?.kind === "running") return;
    setTrial({ kind: "running" });
    try {
      const { asks } = await tryTerminal(chosen.id, mayAsk);
      setTrial(
        asks === null ? { kind: "opened" } : { kind: "asks", app: asks },
      );
    } catch (error) {
      setTrial({ kind: "problem", text: problemFrom(error) });
    }
  }

  return (
    <div className="flex flex-col gap-3">
      <fieldset className="flex flex-col gap-1">
        <legend className="mb-1 text-body">Agents open in {said}</legend>
        {terminals.map((one) => (
          <label key={one.id} className="flex items-baseline gap-2 text-body">
            <input
              type="radio"
              name={name}
              checked={one.id === terminal}
              onChange={() => {
                setTrial(null);
                void save(() => change("terminal", one.id));
              }}
            />
            {one.id === "custom" ? `Your own command (${one.name})` : one.name}
          </label>
        ))}
        {problem !== null && (
          <p role="alert" className="text-error text-small">
            {problem}
          </p>
        )}
      </fieldset>

      <div className="flex flex-wrap items-baseline gap-2">
        <button
          type="button"
          aria-disabled={chosen === undefined || trial?.kind === "running"}
          onClick={() => attempt(false)}
          className={button}
        >
          Try it
        </button>
        <div role="status" className="min-w-40 flex-1 text-ink-soft text-small">
          {chosen === undefined && "Choose one first"}
          {trial?.kind === "running" && "Opening…"}
          {trial?.kind === "opened" && "A window should be open now"}
          {trial?.kind === "problem" && (
            <span className="text-error">{trial.text}</span>
          )}
          {trial?.kind === "asks" && (
            <span className="flex flex-wrap items-baseline gap-2">
              macOS may ask whether Deckhand may control {trial.app}. Deckhand
              needs that to open windows there.
              <button
                type="button"
                onClick={() => attempt(true)}
                className={button}
              >
                Continue
              </button>
            </span>
          )}
        </div>
      </div>

      <TextSetting
        label="Another terminal"
        value={terminalCommand ?? ""}
        placeholder="wezterm start -- {command}"
        hint="The command that opens a window there, with {command} in the place of the agent. It then appears in the list."
        onSave={(text) => change("terminalCommand", orNull(text))}
      />
    </div>
  );
}
