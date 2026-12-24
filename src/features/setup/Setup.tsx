import { type ReactNode, useEffect, useRef, useState } from "react";
import { problemFrom } from "../../lib/agents";
import { APP_NAME } from "../../lib/app";
import { askForAlerts, type Settings } from "../../lib/settings";
import { button } from "../settings/look";
import { RepoFolders } from "../settings/RepoFolders";
import { TerminalChoice } from "../settings/TerminalChoice";
import { ToolList } from "../settings/ToolList";
import { type Change, useSettings } from "../settings/use-settings";
import { StartPanel } from "../start/StartPanel";

const titles = [
  `Welcome to ${APP_NAME}`,
  "What is installed",
  "Your repos",
  "Your terminal",
  "Your first session",
] as const;
const LAST = titles.length - 1;

/** After this long, it helps to say what usually goes wrong. */
const PATIENCE = 60_000;

/** The way to the first card, instead of an empty deck. */
export function Setup({
  cards,
  onTryDemo,
  onStarted,
  onFinish,
}: {
  /** The ids of the cards there are already. */
  cards: readonly string[];
  onTryDemo: () => void;
  onStarted: (agent: string) => void;
  onFinish: () => void;
}) {
  const [page, setPage] = useState(0);
  const { state, hasFailed, change } = useSettings();
  const title = useRef<HTMLHeadingElement>(null);

  function go(to: number) {
    setPage(to);
    title.current?.focus();
  }

  const problem =
    state?.problem ?? (hasFailed ? "The settings could not be read" : null);
  return (
    <main className="flex h-screen flex-col items-center overflow-y-auto p-4">
      <div className="my-auto flex w-[36rem] max-w-full flex-col gap-4 rounded-session border border-line bg-card p-6">
        <div>
          <p className="text-ink-soft text-small">
            Step {page + 1} of {titles.length}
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
        {page === 0 && <Welcome onTryDemo={onTryDemo} />}
        {page === 1 && (
          <Page text="Only Claude Code is needed. The others add something each. Deckhand installs nothing by itself.">
            <ToolList />
          </Page>
        )}
        {page === 2 && (
          <WithSettings settings={state?.settings ?? null}>
            {({ repoFolders }) => (
              <Page text="Choose the folder your repos are in. Then an agent starts in any of them with one click.">
                <RepoFolders folders={repoFolders} />
              </Page>
            )}
          </WithSettings>
        )}
        {page === 3 && (
          <WithSettings settings={state?.settings ?? null}>
            {(settings) => <YourTerminal settings={settings} change={change} />}
          </WithSettings>
        )}
        {page === LAST && (
          <FirstSession
            cards={cards}
            onStarted={onStarted}
            onFinish={onFinish}
          />
        )}
        <div className="flex items-center gap-2 border-line border-t pt-4">
          {page > 0 && (
            <button
              type="button"
              onClick={() => go(page - 1)}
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
          {page < LAST && (
            <button
              type="button"
              onClick={() => go(page + 1)}
              className="ml-auto rounded-card border border-line bg-raised px-3 py-1.5 text-body text-ink"
            >
              Next
            </button>
          )}
        </div>
      </div>
    </main>
  );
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
