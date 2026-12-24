import {
  type FocusEvent,
  type KeyboardEvent,
  useCallback,
  useEffect,
  useRef,
  useState,
} from "react";
import { DetailsContext } from "../../components/HoverLink";
import { cardOf, problemFrom } from "../../lib/agents";
import { showInOldTab } from "../../lib/bring-in";
import { openConversation } from "../../lib/details";
import type { Session } from "../../lib/session";
import type { ColumnCount } from "../../lib/settings";
import { MyWork } from "../my-work/MyWork";
import { StartPanel } from "../start/StartPanel";
import { Card } from "./card/Card";
import { gridStyle, useCardGrid } from "./card-grid";
import { EmptyState } from "./EmptyState";
import { Header, type Panel } from "./Header";
import { isArrowKey, nextIndex } from "./navigation";
import { useDeckOrder } from "./use-deck-order";
import { usePointerHold } from "./use-pointer-hold";
import { useSlide } from "./use-slide";

export function Deck({
  sessions,
  isDemo,
  terminal = null,
  columns,
  onColumnsChange,
  onSettings,
  wanted = null,
  onShown,
  onClose,
  onTryDemo,
  onLeaveDemo,
}: {
  sessions: readonly Session[];
  isDemo: boolean;
  /** Where agents open outside Deckhand. */
  terminal?: string | null;
  columns: ColumnCount;
  onColumnsChange: (columns: ColumnCount) => void;
  onSettings: () => void;
  /** The session whose card to go to, as soon as it is there. */
  wanted?: string | null;
  onShown?: () => void;
  onClose: (id: string) => void;
  onTryDemo: () => void;
  onLeaveDemo: () => void;
}) {
  const pointer = usePointerHold();
  const [focusInside, setFocusInside] = useState(false);
  const [current, setCurrent] = useState<string | null>(null);
  const room = useRef<HTMLElement>(null);
  const list = useRef<HTMLUListElement>(null);

  // Open details point at a card, so that card must not move away.
  const [openDetails, setOpenDetails] = useState(0);
  const countDetails = useCallback(
    (change: 1 | -1) => setOpenDetails((open) => open + change),
    [],
  );

  const cards = useDeckOrder(
    sessions,
    pointer.held || focusInside || openDetails > 0,
  );
  const grid = useCardGrid(room, cards.length, columns);
  useSlide(list, cards.map(({ id }) => id).join("\n"));

  const [panel, setPanel] = useState<Panel | null>(null);
  const startButton = useRef<HTMLButtonElement>(null);
  const workButton = useRef<HTMLButtonElement>(null);
  const openPanel = useRef<HTMLDivElement>(null);
  const [expanded, setExpanded] = useState<string | null>(null);
  /** The card of an agent that was just started. */
  const [started, setStarted] = useState<string | null>(null);

  /** What the user should know about a card. */
  const [note, setNote] = useState<{ card: string; text: string } | null>(null);

  const closePanel = useCallback(() => {
    setPanel(null);
    const button = panel === "start" ? startButton : workButton;
    button.current?.focus();
  }, [panel]);

  useEffect(() => {
    if (panel === null) return;
    openPanel.current?.focus();
    const onPointerDown = ({ target }: PointerEvent) => {
      if (!(target instanceof Element)) return;
      const isInside =
        openPanel.current?.contains(target) ||
        startButton.current?.contains(target) ||
        workButton.current?.contains(target) ||
        // Details open outside the panel, although they belong to it.
        target.closest("[role=tooltip]");
      if (!isInside) setPanel(null);
    };
    const onKeyDown = ({ key }: globalThis.KeyboardEvent) => {
      if (key === "Escape") closePanel();
    };
    window.addEventListener("pointerdown", onPointerDown);
    window.addEventListener("keydown", onKeyDown);
    return () => {
      window.removeEventListener("pointerdown", onPointerDown);
      window.removeEventListener("keydown", onKeyDown);
    };
  }, [panel, closePanel]);

  useEffect(() => {
    if (isDemo) return;
    const onKeyDown = (event: globalThis.KeyboardEvent) => {
      const { key, target, metaKey, ctrlKey, altKey } = event;
      if (key.toLowerCase() !== "n" || metaKey || ctrlKey || altKey) return;
      // Letters typed into a field or a terminal belong there.
      const isTyping =
        target instanceof Element && target.closest("input, textarea");
      if (isTyping) return;
      event.preventDefault();
      setPanel("start");
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [isDemo]);

  function goToStarted(agent: string) {
    setPanel(null);
    setStarted(cardOf(agent));
  }

  async function goToBroughtIn(agent: string) {
    goToStarted(agent);
    const text = await showInOldTab(agent).catch(problemFrom);
    if (text !== null) setNote({ card: cardOf(agent), text });
  }

  function findCard(id: string): HTMLElement | null {
    const card = list.current?.querySelector(`[data-id="${CSS.escape(id)}"]`);
    return card instanceof HTMLElement ? card : null;
  }

  // The card can arrive a moment after the agent has started.
  useEffect(() => {
    if (started === null) return;
    const card = findCard(started);
    if (!card) return;
    card.scrollIntoView({ block: "nearest" });
    card.querySelector("textarea")?.focus({ preventScroll: true });
    setStarted(null);
  });

  function goToCard(id: string) {
    const card = findCard(id);
    card?.scrollIntoView({ block: "nearest" });
    card?.focus({ preventScroll: true });
  }

  useEffect(() => {
    if (wanted === null || isDemo) return;
    setPanel(null);
    goToCard(wanted);
    onShown?.();
  });

  const isLarge = ({ id, agent }: Session) => id === expanded && agent !== null;

  // Exactly one card is in the Tab order. Arrow keys move between them.
  const currentIndex = Math.max(
    0,
    cards.findIndex(({ id }) => id === current),
  );

  // Codex keeps its conversations in another way.
  const canRead = ({ tool }: Session) => tool === "claude" && !isDemo;

  function read({ id }: Session) {
    openConversation(id).catch((error: unknown) =>
      setNote({ card: id, text: problemFrom(error) }),
    );
  }

  function onKeyDown(event: KeyboardEvent<HTMLLIElement>, index: number) {
    const session = cards[index];
    const isOnCard = event.target === event.currentTarget;
    if (event.key === "Enter" && isOnCard && session && canRead(session)) {
      event.preventDefault();
      read(session);
      return;
    }
    // Arrow keys pressed inside a card's buttons belong to the button.
    if (!isOnCard || !isArrowKey(event.key)) return;
    event.preventDefault();
    if (!list.current) return;
    const next = nextIndex(event.key, index, cards.length, grid.columns);
    const card = list.current.children[next];
    if (card instanceof HTMLElement) card.focus();
  }

  function onBlur(event: FocusEvent<HTMLElement>) {
    if (!event.currentTarget.contains(event.relatedTarget)) {
      setFocusInside(false);
    }
  }

  function close(id: string, index: number) {
    onClose(id);
    // The focused button is about to go away, so move focus to a neighbour.
    const neighbour =
      list.current?.children[index + 1] ?? list.current?.children[index - 1];
    if (neighbour instanceof HTMLElement) neighbour.focus();
    else setFocusInside(false);
  }

  return (
    <div className="flex h-screen flex-col">
      <Header
        sessions={sessions}
        isDemo={isDemo}
        onLeaveDemo={onLeaveDemo}
        columns={columns}
        onColumnsChange={onColumnsChange}
        panel={panel}
        onToggle={(next) => setPanel((open) => (open === next ? null : next))}
        onSettings={onSettings}
        startButton={startButton}
        workButton={workButton}
      />
      {panel !== null && !isDemo && (
        // Takes no room, so the cards behind it stay where they are.
        <div className="relative z-5 h-0">
          <div
            ref={openPanel}
            tabIndex={-1}
            className="absolute top-1 right-(--deck-gap) flex max-h-[calc(100vh-5rem)] max-w-[calc(100vw-1rem)] outline-none"
          >
            {panel === "work" ? (
              <MyWork
                sessions={sessions}
                onClose={closePanel}
                onGoToAgent={goToCard}
                onStarted={goToStarted}
              />
            ) : (
              <StartPanel onClose={closePanel} onStarted={goToStarted} />
            )}
          </div>
        </div>
      )}
      {/* These sit on main, not the list, because the list goes away when the
          last card closes and would never report that the pointer left. */}
      <main
        ref={room}
        className="min-h-0 flex-1 overflow-y-auto p-(--deck-gap)"
        onPointerMove={pointer.hold}
        onPointerLeave={pointer.release}
        onFocus={(event) =>
          // Only keyboard focus. A mouse click leaves focus behind on the card.
          setFocusInside(event.target.matches(":focus-visible"))
        }
        onBlur={onBlur}
      >
        <DetailsContext value={countDetails}>
          {cards.length === 0 ? (
            <EmptyState
              onTryDemo={onTryDemo}
              onStart={() => setPanel("start")}
            />
          ) : (
            <ul
              ref={list}
              aria-label="Sessions"
              // All cards are the same size and fill the window together.
              className="grid gap-(--deck-gap)"
              style={gridStyle(grid)}
            >
              {cards.map((session, index) => (
                <li
                  key={session.id}
                  data-id={session.id}
                  className="min-w-0 rounded-session"
                  tabIndex={index === currentIndex ? 0 : -1}
                  onFocus={() => setCurrent(session.id)}
                  onKeyDown={(event) => onKeyDown(event, index)}
                >
                  <div
                    className={
                      isLarge(session)
                        ? "fixed inset-4 z-20 rounded-session shadow-xl"
                        : "h-full"
                    }
                  >
                    <Card
                      session={session}
                      terminal={terminal}
                      isExpanded={isLarge(session)}
                      onExpand={(large) =>
                        setExpanded(large ? session.id : null)
                      }
                      onLeaveTerminal={() => goToCard(session.id)}
                      note={note?.card === session.id ? note.text : null}
                      onNoteRead={() => setNote(null)}
                      onBroughtIn={goToBroughtIn}
                      onRead={canRead(session) ? () => read(session) : null}
                      onClose={(id) => close(id, index)}
                    />
                  </div>
                </li>
              ))}
            </ul>
          )}
        </DetailsContext>
      </main>
    </div>
  );
}
