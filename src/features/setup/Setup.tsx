import { type ReactNode, useEffect, useRef, useState } from "react";
import { problemFrom } from "../../lib/agents";
import { APP_NAME } from "../../lib/app";
import {
  type AgentName,
  askForAlerts,
  loadAgents,
  type Settings,
} from "../../lib/settings";
import { withAgent } from "../../lib/tool-look";
import { AgentList } from "../settings/AgentList";
import { button } from "../settings/look";
import { RepoFolders } from "../settings/RepoFolders";
import { TerminalChoice } from "../settings/TerminalChoice";
import { ToolList } from "../settings/ToolList";
import { type Change, useSettings } from "../settings/use-settings";
import { StartPanel } from "../start/StartPanel";
import { AllowCodex } from "./AllowCodex";

const titles = {
  welcome: `Welcome to ${APP_NAME}`,
  agents: "Your agents",
  tools: "What is installed",
  codex: "Allow Codex",
  repos: "Your repos",
  terminal: "Your terminal",
  session: "Your first session",
};
type PageName = keyof typeof titles;
const ALL: readonly PageName[] = [
  "welcome",
  "agents",
  "tools",
  "codex",
  "repos",
  "terminal",
  "session",
];

/** After this long, it helps to say what usually goes wrong. */
const PATIENCE = 60_000;

/** The way to the first card, instead of an empty deck. */
export function Setup({
  cards,
  waitsForCodex,
  onTryDemo,
  onStarted,
  onFinish,
}: {
  /** The ids of the cards there are already. */
  cards: readonly string[];
  /** Codex has not reported anything yet, so the user may have to allow it. */
  waitsForCodex: boolean;
  onTryDemo: () => void;
  onStarted: (agent: string) => void;
  onFinish: () => void;
}) {
  const [page, setPage] = useState<PageName>("welcome");
  /** The step stays once it was there, also after Codex was allowed. */
  const [hasCodexStep, setHasCodexStep] = useState(waitsForCodex);
  if (waitsForCodex && !hasCodexStep) setHasCodexStep(true);
  const { state, hasFailed, change } = useSettings();
  const {
    picked,
    installed,
    pick,
    problem: pickProblem,
  } = usePicked(state?.settings.agents);
  const [isSaving, setIsSaving] = useState(false);
  const [notSaved, setNotSaved] = useState<string | null>(null);
  const used = page === "welcome" ? undefined : (picked ?? undefined);
  const usesCodex =
    used === undefined ||
    used.includes("codex") ||
    used.includes("codexDesktop");
  const pages = ALL.filter(
    (name) => name !== "codex" || (hasCodexStep && usesCodex),
  );
  const index = pages.indexOf(page);
  const previous = pages[index - 1];
  const next = pages[index + 1];
  const title = useRef<HTMLHeadingElement>(null);

  function go(to: PageName) {
    setPage(to);
    title.current?.focus();
  }

  async function goOn(to: PageName) {
    if (page !== "agents" || picked === null) return go(to);
    setIsSaving(true);
    setNotSaved(null);
    try {
      await change("agents", picked);
      go(to);
    } catch (error) {
      setNotSaved(problemFrom(error));
    }
    setIsSaving(false);
  }
  const mustPick =
    page === "agents" && (picked === null || picked.length === 0);

  const problem =
    notSaved ??
    pickProblem ??
    state?.problem ??
    (hasFailed ? "The settings could not be read" : null);
  return (
    <main className="flex h-screen flex-col items-center overflow-y-auto p-4">
      <div className="my-auto flex w-[36rem] max-w-full flex-col gap-4 rounded-session border border-line bg-card p-6">
        <div>
          <p className="text-ink-soft text-small">
            Step {index + 1} of {pages.length}
          </p>
          <h1
            ref={title}
            tabIndex={-1}
            className="font-semibold text-title outline-none"
          >
            {titles[page]}
          </h1>
        </div>
        {problem !== null && (
          <p role="alert" className="text-body text-error">
            {problem}
          </p>
        )}
        {page === "welcome" && <Welcome onTryDemo={onTryDemo} />}
        {page === "agents" && (
          <Page text="Check the ones you want to use. Those that are missing are installed when you press Next. So is tmux, which runs Claude Code and Codex in the cards.">
            {picked === null ? (
              <p className="text-ink-soft text-small">Loading…</p>
            ) : (
              <AgentList
                chosen={picked}
                installed={installed}
                isBusy={isSaving}
                onChange={pick}
              />
            )}
          </Page>
        )}
        {page === "tools" && (
          <Page text="Your agents, and the tools around them. You can go on while something is being installed.">
            <ToolList
              agents={picked ?? []}
              toInstall={wanted(picked ?? [])}
              onPick={(name) => {
                const next = withAgent(picked ?? [], name);
                pick(next);
                change("agents", next).catch((error: unknown) =>
                  setNotSaved(problemFrom(error)),
                );
              }}
            />
          </Page>
        )}
        {page === "codex" && <AllowCodex isWaiting={waitsForCodex} />}
        {page === "repos" && (
          <WithSettings settings={state?.settings ?? null}>
            {({ repoFolders }) => (
              <Page text="Choose the folder your repos are in. Then an agent starts in any of them with one click.">
                <RepoFolders folders={repoFolders} />
              </Page>
            )}
          </WithSettings>
        )}
        {page === "terminal" && (
          <WithSettings settings={state?.settings ?? null}>
            {(settings) => <YourTerminal settings={settings} change={change} />}
          </WithSettings>
        )}
        {page === "session" && (
          <FirstSession
            cards={cards}
            onStarted={onStarted}
            onFinish={onFinish}
          />
        )}
        <div className="flex items-center gap-2 border-line border-t pt-4">
          {previous !== undefined && (
            <button
              type="button"
              onClick={() => go(previous)}
              className={button}
            >
              Back
            </button>
          )}
          <button
            type="button"
            onClick={onFinish}
            className="rounded-card px-2 py-1 text-ink-soft text-small"
          >
            Skip setup
          </button>
          {next !== undefined && (
            <button
              type="button"
              aria-disabled={isSaving || mustPick}
              onClick={() => {
                if (!isSaving && !mustPick) void goOn(next);
              }}
              className="ml-auto rounded-card border border-line bg-raised px-3 py-1.5 text-body text-ink aria-disabled:text-ink-faint"
            >
              Next
            </button>
          )}
        </div>
      </div>
    </main>
  );
}

/** The agents that are checked. Those on this Mac at first, so that nothing is
 * installed that nobody asked for. */
function usePicked(saved: readonly AgentName[] | undefined) {
  const [installed, setInstalled] = useState<AgentName[] | null>(null);
  const [chosen, pick] = useState<AgentName[] | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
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
  const first =
    saved && installed && saved.filter((name) => installed.includes(name));
  return { picked: chosen ?? first ?? null, installed, pick, problem };
}

/** What is installed for these agents, as far as it is missing. */
function wanted(agents: readonly AgentName[]): (AgentName | "tmux")[] {
  const inCards = agents.some((name) => name === "claude" || name === "codex");
  return inCards ? ["tmux", ...agents] : [...agents];
}

function Page({ text, children }: { text: string; children?: ReactNode }) {
  return (
    <>
      <p className="text-body">{text}</p>
      {children}
    </>
  );
}

function Welcome({ onTryDemo }: { onTryDemo: () => void }) {
  return (
    <Page
      text={`${APP_NAME} shows every Claude Code and Codex session on this Mac as a card. You see at a glance which agent works, which one is done and which one waits for you.`}
    >
      <button
        type="button"
        onClick={onTryDemo}
        className={`${button} self-start`}
      >
        Try demo mode
      </button>
    </Page>
  );
}

function WithSettings({
  settings,
  children,
}: {
  settings: Settings | null;
  children: (settings: Settings) => ReactNode;
}) {
  if (settings === null) {
    return <p className="text-ink-soft text-small">Loading…</p>;
  }
  return children(settings);
}

function YourTerminal(props: { settings: Settings; change: Change }) {
  return (
    <Page text="An agent runs in its card. With one click it also opens in a window of your terminal.">
      <TerminalChoice {...props} />
    </Page>
  );
}

function FirstSession({
  cards,
  onStarted,
  onFinish,
}: {
  cards: readonly string[];
  onStarted: (agent: string) => void;
  onFinish: () => void;
}) {
  /** Those that were there before this page. */
  const [earlier] = useState(cards);
  const [isStarting, setIsStarting] = useState(false);
  const [isLate, setIsLate] = useState(false);
  const isDone = useRef(false);

  useEffect(() => {
    askForAlerts().catch((error: unknown) => {
      // The setup goes on without alerts.
      console.error("macOS was not asked about alerts:", problemFrom(error));
    });
    const timer = window.setTimeout(() => setIsLate(true), PATIENCE);
    return () => window.clearTimeout(timer);
  }, []);

  useEffect(() => {
    if (isDone.current || cards.every((id) => earlier.includes(id))) return;
    isDone.current = true;
    onFinish();
  });

  if (earlier.length > 0) {
    return (
      <Page
        text={
          earlier.length === 1
            ? "Your first card is already there."
            : `${earlier.length} cards are already there.`
        }
      >
        <button
          type="button"
          onClick={onFinish}
          className="self-start rounded-card border border-line bg-raised px-3 py-1.5 text-body text-ink"
        >
          Show the cards
        </button>
      </Page>
    );
  }
  return (
    <Page text="Start Claude Code in any terminal, or start an agent here. Its card appears by itself.">
      {isStarting ? (
        <StartPanel
          onClose={() => setIsStarting(false)}
          onStarted={onStarted}
        />
      ) : (
        <button
          type="button"
          onClick={() => setIsStarting(true)}
          className={`${button} self-start`}
        >
          Start an agent
        </button>
      )}
      <p role="status" className="text-ink-soft text-small">
        {isLate
          ? "Nothing yet? Sessions that were already open do not know Deckhand. Quit Claude Code there and start it again."
          : "Waiting for the first card…"}
      </p>
    </Page>
  );
}
