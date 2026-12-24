import { type ReactNode, useEffect, useId, useState } from "react";
import { Segmented } from "../../components/Segmented";
import { problemFrom } from "../../lib/agents";
import {
  type AgentName,
  type FileApp,
  loadAgents,
  loadFileApps,
  openSettingsFile,
  type Settings,
  showSetup,
  type Theme,
} from "../../lib/settings";
import { columnOptions } from "../deck/Header";
import { AgentList } from "./AgentList";
import { EditorSelect } from "./EditorSelect";
import { button } from "./look";
import { OrgList } from "./OrgList";
import { RepoFolders } from "./RepoFolders";
import { TerminalChoice } from "./TerminalChoice";
import { TextSetting } from "./TextSetting";
import { useSaving } from "./use-saving";
import { type Change, useSettings } from "./use-settings";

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

function AgentsInUse({
  chosen,
  onSave,
}: {
  chosen: readonly AgentName[];
  onSave: (agents: AgentName[]) => Promise<void>;
}) {
  const [isBusy, setIsBusy] = useState(false);
  const [installed, setInstalled] = useState<AgentName[] | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const { save, said } = useSaving();
  useEffect(() => {
    let isGone = false;
    loadAgents().then(
      (found) => {
        if (!isGone) setInstalled(found);
      },
      (error: unknown) => {
        if (!isGone) setProblem(problemFrom(error));
      },
    );
    return () => {
      isGone = true;
    };
  }, []);
  return (
    <div className="flex flex-col gap-1">
      <AgentList
        chosen={chosen}
        installed={installed}
        isBusy={isBusy}
        onChange={async (agents) => {
          setIsBusy(true);
          await save(() => onSave(agents));
          setIsBusy(false);
        }}
      />
      {problem !== null && (
        <p role="alert" className="text-error text-small">
          {problem}
        </p>
      )}
      {said}
    </div>
  );
}

function GitHubOrgs({
  orgs,
  onSave,
}: {
  orgs: readonly string[];
  onSave: (orgs: string[]) => Promise<void>;
}) {
  const [isBusy, setIsBusy] = useState(false);
  const { save, said } = useSaving();
  async function change(next: string[]) {
    setIsBusy(true);
    await save(() => onSave(next));
    setIsBusy(false);
  }
  return (
    <div className="flex flex-col gap-1">
      <OrgList
        orgs={orgs}
        isBusy={isBusy}
        onAdd={(org) => change([...orgs, org])}
        onRemove={(org) => change(orgs.filter((one) => one !== org))}
      />
      <p className="text-ink-soft text-small">
        Where a repo is looked for when you type only its name, from top to
        bottom. Your own account comes last.
      </p>
      {said}
    </div>
  );
}

/** Which app opens files, such as the settings file. */
function FilesOpenWith({
  chosen,
  onSave,
}: {
  chosen: string | null;
  onSave: (app: string | null) => Promise<void>;
}) {
  const [apps, setApps] = useState<FileApp[] | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const { save, said } = useSaving();
  useEffect(() => {
    let isGone = false;
    loadFileApps().then(
      (found) => {
        if (!isGone) setApps(found);
      },
      (error: unknown) => {
        if (!isGone) setProblem(problemFrom(error));
      },
    );
    return () => {
      isGone = true;
    };
  }, []);
  return (
    <div className="flex flex-col items-start gap-1">
      <div className="flex flex-wrap items-baseline gap-x-2">
        <span aria-hidden="true" className="text-body">
          Open files with
        </span>
        {said}
      </div>
      <EditorSelect
        apps={apps}
        value={chosen}
        onChange={(app) => void save(() => onSave(app))}
      />
      <p className="text-ink-soft text-small">
        For files Deckhand opens, such as its settings file
      </p>
      {problem !== null && (
        <p role="alert" className="text-error text-small">
          {problem}
        </p>
      )}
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
  return (
    <>
      <Section title="Terminal">
        <TerminalChoice settings={settings} change={change} />
      </Section>

      <Section title="Agents you use">
        <AgentsInUse
          chosen={settings.agents}
          onSave={(agents) => change("agents", agents)}
        />
      </Section>

      <Section title="Repo folders">
        <RepoFolders folders={settings.repoFolders} />
      </Section>

      <Section title="GitHub orgs">
        <GitHubOrgs
          orgs={settings.githubOrgs}
          onSave={(orgs) => change("githubOrgs", orgs)}
        />
      </Section>

      <Section title="Prompts">
        <TextSetting
          label="Default issue prompt"
          value={settings.issuePrompt}
          rows={3}
          hint="{url}, {number}, {title} and {branch} are filled in"
          onSave={(text) => change("issuePrompt", text)}
        />
        <TextSetting
          label="Default pull request prompt"
          value={settings.pullRequestPrompt}
          rows={3}
          hint="{url}, {number}, {title} and {branch} are filled in"
          onSave={(text) => change("pullRequestPrompt", text)}
        />
      </Section>

      <Section title="Files">
        <FilesOpenWith
          chosen={settings.openFilesWith}
          onSave={(app) => change("openFilesWith", app)}
        />
      </Section>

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
    </>
  );
}
