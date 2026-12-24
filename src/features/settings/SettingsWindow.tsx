import { type ReactNode, useEffect, useId, useState } from "react";
import { Segmented } from "../../components/Segmented";
import { problemFrom } from "../../lib/agents";
import {
  openSettingsFile,
  type Settings,
  showSetup,
  type Theme,
} from "../../lib/settings";
import { columnOptions } from "../deck/Header";
import { button } from "./look";
import { RepoFolders } from "./RepoFolders";
import { TerminalChoice } from "./TerminalChoice";
import { TextSetting } from "./TextSetting";
import { ToolList } from "./ToolList";
import { useSaving } from "./use-saving";
import { type Change, useSettings } from "./use-settings";
import { linesOf, minutesOf, orNull } from "./values";

const themes: readonly { value: Theme; label: string }[] = [
  { value: "system", label: "System" },
  { value: "light", label: "Light" },
  { value: "dark", label: "Dark" },
];

/** Everything that can be chosen. Each change is saved at once. */
export function SettingsWindow() {
  const { state, hasFailed, change } = useSettings();
  const [problem, setProblem] = useState<string | null>(null);

  function attempt(work: Promise<void>) {
    setProblem(null);
    work.catch((error: unknown) => setProblem(problemFrom(error)));
  }

  const fileProblem = state?.problem ?? null;
  return (
    <main className="flex h-screen flex-col">
      <h1 className="sr-only">Settings</h1>
      {(fileProblem !== null || hasFailed) && (
        <p role="alert" className="bg-card px-4 py-2 text-body text-error">
          {fileProblem ?? "The settings could not be read"}
          {fileProblem !== null &&
            " Nothing can be changed here until that is corrected."}
        </p>
      )}
      <div className="min-h-0 flex-1 divide-y divide-line overflow-y-auto">
        {state !== null && (
          <fieldset
            disabled={fileProblem !== null}
            className="min-w-0 divide-y divide-line"
          >
            <legend className="sr-only">Settings</legend>
            <Sections settings={state.settings} change={change} />
          </fieldset>
        )}
        <Section title="What is installed">
          <ToolList />
        </Section>
      </div>
      <footer className="flex flex-wrap items-baseline gap-2 border-line border-t bg-card px-4 py-2">
        <button
          type="button"
          onClick={() => attempt(openSettingsFile())}
          className={button}
        >
          Open the settings file
        </button>
        <button
          type="button"
          onClick={() => attempt(showSetup())}
          className={button}
        >
          Show the first steps again
        </button>
        {problem !== null && (
          <p role="alert" className="text-error text-small">
            {problem}
          </p>
        )}
      </footer>
    </main>
  );
}

function Section({ title, children }: { title: string; children: ReactNode }) {
  const id = useId();
  return (
    <section aria-labelledby={id} className="flex flex-col gap-4 px-4 py-4">
      <h2 id={id} className="font-semibold text-title">
        {title}
      </h2>
      {children}
    </section>
  );
}

/** A row of choices. The new one is on at once, and off again if it fails. */
function Choice<T extends string | number>({
  label,
  options,
  value,
  onSave,
}: {
  label: string;
  options: readonly { value: T; label: string }[];
  value: T;
  onSave: (value: T) => Promise<void>;
}) {
  const [chosen, setChosen] = useState<T | null>(null);
  const { save, said } = useSaving();
  // biome-ignore lint/correctness/useExhaustiveDependencies: only for a new value
  useEffect(() => setChosen(null), [value]);
  return (
    <div className="flex flex-wrap items-center gap-2">
      <span aria-hidden="true" className="text-body">
        {label}
      </span>
      <Segmented
        legend={label}
        options={options}
        value={chosen ?? value}
        onChange={async (next) => {
          setChosen(next);
          await save(() => onSave(next));
          setChosen((now) => (now === next ? null : now));
        }}
      />
      {said}
    </div>
  );
}

function Sections({
  settings,
  change,
}: {
  settings: Settings;
  change: Change;
}) {
  function saveMinutes(key: "longWorkMinutes" | "reminderMinutes") {
    return (text: string) => {
      const minutes = minutesOf(text);
      return minutes === null
        ? Promise.reject("This has to be a whole number of minutes")
        : change(key, minutes);
    };
  }

  return (
    <>
      <Section title="Look">
        <Choice
          label="Appearance"
          options={themes}
          value={settings.theme}
          onSave={(theme) => change("theme", theme)}
        />
        <Choice
          label="Columns"
          options={columnOptions}
          value={settings.columns}
          onSave={(columns) => change("columns", columns)}
        />
      </Section>

      <Section title="Agents">
        <div className="flex flex-col gap-1">
          <h3 className="text-body">Folders with your repos</h3>
          <RepoFolders folders={settings.repoFolders} />
        </div>
        <TextSetting
          label="GitHub owner"
          value={settings.githubOwner ?? ""}
          placeholder="Your own account"
          hint="Whose repo is meant when you type only its name"
          onSave={(text) => change("githubOwner", orNull(text))}
        />
        <TextSetting
          label="First prompt for an issue"
          value={settings.issuePrompt}
          rows={3}
          hint="{url}, {number}, {title} and {branch} are filled in"
          onSave={(text) => change("issuePrompt", text)}
        />
        <TextSetting
          label="First prompt for a pull request"
          value={settings.pullRequestPrompt}
          rows={3}
          hint="{url}, {number}, {title} and {branch} are filled in"
          onSave={(text) => change("pullRequestPrompt", text)}
        />
      </Section>

      <Section title="Terminal">
        <TerminalChoice settings={settings} change={change} />
      </Section>

      <Section title="My work">
        <TextSetting
          label="Leave out"
          value={settings.hide.join("\n")}
          rows={3}
          placeholder={"some-owner\nowner/repo"}
          hint="Owners, or repos as owner/repo, one on each line"
          onSave={(text) => change("hide", linesOf(text))}
        />
        <TextSetting
          label="AI reviewers"
          value={settings.reviewBots.join("\n")}
          rows={2}
          hint="GitHub accounts whose reviews do not count as a person's, one on each line. Accounts that GitHub calls bots never count"
          onSave={(text) => change("reviewBots", linesOf(text))}
        />
        <TextSetting
          label="Names of branches"
          value={settings.issueBranch}
          hint="How a branch names its issue. <number> stands for the issue's number"
          onSave={(text) => change("issueBranch", text.trim())}
        />
      </Section>

      <Section title="Alerts">
        <TextSetting
          label="Tell me when work is done that took this many minutes"
          value={String(settings.longWorkMinutes)}
          isShort
          hint="0 is never"
          onSave={saveMinutes("longWorkMinutes")}
        />
        <TextSetting
          label="Remind me when an agent has waited for me this many minutes"
          value={String(settings.reminderMinutes)}
          isShort
          hint="Once each time it waits. 0 is never"
          onSave={saveMinutes("reminderMinutes")}
        />
      </Section>
    </>
  );
}
