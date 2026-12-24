import { type ReactNode, useEffect, useRef, useState } from "react";
import { IconButton } from "../../../components/IconButton";
import {
  AppIcon,
  CodeIcon,
  PopOutIcon,
  TerminalIcon,
} from "../../../components/icons";
import { problemFrom } from "../../../lib/agents";
import {
  goToSession,
  loadTerminals,
  type OutsideTerminal,
  popOut,
  type Went,
} from "../../../lib/places";
import type { Place, Session } from "../../../lib/session";
import { placeWords } from "./place-words";

const choice = "rounded-card border border-line px-2 py-0.5 text-ink";

const icons: Record<Place["kind"], ReactNode> = {
  terminal: <TerminalIcon />,
  editor: <CodeIcon />,
  claude: <AppIcon />,
  app: <AppIcon />,
};

type Notice =
  | { kind: "near" | "problem"; message: string }
  | { kind: "explain"; app: string; goOn: () => void }
  | { kind: "choose"; terminals: OutsideTerminal[]; problem: string | null };

/**
 * The button that goes to where a session runs, or opens an agent in a window
 * of its own, and what the card has to say about it.
 */
export function useGoTo(
  session: Session,
  terminal: string | null,
): { button: ReactNode; notice: ReactNode } {
  const { id, title, agent, place } = session;
  const [notice, setNotice] = useState<Notice | null>(null);
  const [remember, setRemember] = useState(true);
  const [isBusy, setIsBusy] = useState(false);
  const isGone = useRef(false);
  useEffect(() => {
    isGone.current = false;
    return () => {
      isGone.current = true;
    };
  }, []);

  const outside = agent?.outside ?? null;
  const canPopOut = agent !== null && !agent.hasEnded && outside === null;
  const words = placeWords({
    place,
    isAgent: agent !== null,
    outside: outside?.app ?? null,
    terminal,
  });

  async function attempt(work: () => Promise<Notice | null>) {
    if (isBusy) return;
    setIsBusy(true);
    setNotice(null);
    let next: Notice | null;
    try {
      next = await work();
    } catch (error) {
      next = { kind: "problem", message: problemFrom(error) };
    }
    if (isGone.current) return;
    setNotice(next);
    setIsBusy(false);
  }

  /** Goes there. When macOS will ask, the card explains that first. */
  function go(way: (mayAsk: boolean) => Promise<Went>, mayAsk = false) {
    return attempt(async () => {
      const went = await way(mayAsk);
      switch (went.kind) {
        case "there":
          return null;
        case "near":
          return went;
        case "explain":
          return { ...went, goOn: () => go(way, true) };
        case "choose":
          setRemember(true);
          return went;
      }
    });
  }

  function open(wanted: OutsideTerminal["id"] | null, isUsual: boolean) {
    if (agent === null) return;
    void go((mayAsk) =>
      popOut({ agent: agent.id, terminal: wanted, remember: isUsual, mayAsk }),
    );
  }

  function choose() {
    return attempt(async () => {
      const terminals = await loadTerminals();
      setRemember(false);
      return { kind: "choose", terminals, problem: null };
    });
  }

  const hasButton =
    words !== null && (agent === null || canPopOut || outside !== null);
  const icon = canPopOut ? (
    <PopOutIcon />
  ) : (
    icons[agent === null && place !== null ? place.kind : "terminal"]
  );
  const button = hasButton && (
    <IconButton
      label={`${words}: ${title}`}
      hint={words}
      aria-disabled={isBusy}
      onClick={() => {
        if (canPopOut) open(null, false);
        else void go((mayAsk) => goToSession(id, mayAsk));
      }}
      onContextMenu={(event) => {
        event.preventDefault();
        if (canPopOut) void choose();
      }}
      onKeyDown={(event) => {
        // The same as a right click, for the keyboard.
        if (event.key !== "ArrowDown" || !canPopOut) return;
        event.preventDefault();
        void choose();
      }}
    >
      {icon}
    </IconButton>
  );

  const close = (
    <button
      type="button"
      onClick={() => setNotice(null)}
      className="rounded-card px-1 text-ink-soft"
    >
      {notice?.kind === "near" || notice?.kind === "problem" ? "OK" : "Cancel"}
    </button>
  );

  return {
    button,
    notice: notice !== null && (
      <div
        role={notice.kind === "problem" ? "alert" : "status"}
        className="mt-2 flex shrink-0 flex-wrap items-center gap-2 rounded-card bg-raised p-2 text-small"
      >
        {(notice.kind === "near" || notice.kind === "problem") && (
          <p
            className={`min-w-40 flex-1 break-words ${notice.kind === "problem" ? "text-error" : ""}`}
          >
            {notice.message}
          </p>
        )}
        {notice.kind === "explain" && (
          <>
            <p className="min-w-40 flex-1">
              macOS may ask whether Deckhand may control {notice.app}. Deckhand
              only opens windows and chooses tabs, and never types in them.
            </p>
            <button type="button" onClick={notice.goOn} className={choice}>
              Continue
            </button>
          </>
        )}
        {notice.kind === "choose" && (
          <>
            <p className="w-full">
              {notice.problem !== null && `${notice.problem}. `}
              Open this agent in:
            </p>
            {notice.terminals.map(({ id: wanted, name }) => (
              <button
                key={wanted}
                type="button"
                onClick={() => open(wanted, remember)}
                className={choice}
              >
                {name}
              </button>
            ))}
            <label className="flex items-center gap-1">
              <input
                type="checkbox"
                checked={remember}
                onChange={({ target }) => setRemember(target.checked)}
              />
              From now on
            </label>
          </>
        )}
        {close}
      </div>
    ),
  };
}
