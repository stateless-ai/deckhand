import {
  type FocusEvent,
  type KeyboardEvent,
  type ReactNode,
  useCallback,
  useEffect,
  useRef,
  useState,
} from "react";
import { DetailsContext } from "../../components/HoverLink";
import type { Session } from "../../lib/session";
import { MyWork } from "../my-work/MyWork";
import { Card } from "./card/Card";
import { EmptyState } from "./EmptyState";
import { type ColumnCount, Header } from "./Header";
import { isArrowKey, nextIndex } from "./navigation";
import { useDeckOrder } from "./use-deck-order";
import { usePointerHold } from "./use-pointer-hold";
import { useSlide } from "./use-slide";

// The chosen number is the most that is shown. Narrow windows get fewer. Four
// must fit the size the window opens at, or the switch looks broken.
const columnClasses: Record<ColumnCount, string> = {
  2: "grid-cols-1 min-[600px]:grid-cols-2",
  3: "grid-cols-1 min-[600px]:grid-cols-2 min-[860px]:grid-cols-3",
  4: "grid-cols-1 min-[600px]:grid-cols-2 min-[860px]:grid-cols-3 min-[1120px]:grid-cols-4",
};

function shownColumns(list: HTMLElement): number {
  const tracks = getComputedStyle(list).gridTemplateColumns;
  return Math.max(1, tracks.split(" ").filter(Boolean).length);
}

export function Deck({
  sessions,
  isDemo,
  notice,
  wanted = null,
  onShown,
  onClose,
  onTryDemo,
  onLeaveDemo,
}: {
  sessions: readonly Session[];
  isDemo: boolean;
  /** Shown between the header and the cards. */
  notice?: ReactNode;
  /** The session whose card to go to, as soon as it is there. */
  wanted?: string | null;
  onShown?: () => void;
  onClose: (id: string) => void;
  onTryDemo: () => void;
  onLeaveDemo: () => void;
}) {
  const [columns, setColumns] = useState<ColumnCount>(3);
  const pointer = usePointerHold();
  const [focusInside, setFocusInside] = useState(false);
  const [current, setCurrent] = useState<string | null>(null);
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
  useSlide(list, cards.map(({ id }) => id).join("\n"));

  const [isWorkOpen, setWorkOpen] = useState(false);
  const workButton = useRef<HTMLButtonElement>(null);
  const workPanel = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!isWorkOpen) return;
    workPanel.current?.focus();
    const onPointerDown = ({ target }: PointerEvent) => {
      if (!(target instanceof Element)) return;
      const isInside =
        workPanel.current?.contains(target) ||
        workButton.current?.contains(target) ||
        // Details open outside the panel, although they belong to it.
        target.closest("[role=tooltip]");
      if (!isInside) setWorkOpen(false);
    };
    const onKeyDown = ({ key }: globalThis.KeyboardEvent) => {
      if (key !== "Escape") return;
      setWorkOpen(false);
      workButton.current?.focus();
    };
    window.addEventListener("pointerdown", onPointerDown);
    window.addEventListener("keydown", onKeyDown);
    return () => {
      window.removeEventListener("pointerdown", onPointerDown);
      window.removeEventListener("keydown", onKeyDown);
    };
  }, [isWorkOpen]);

  function closeWork() {
    setWorkOpen(false);
    workButton.current?.focus();
  }

  function goToCard(id: string) {
    const card = list.current?.querySelector(`[data-id="${CSS.escape(id)}"]`);
    if (!(card instanceof HTMLElement)) return;
    card.scrollIntoView({ block: "nearest" });
    card.focus({ preventScroll: true });
  }

  useEffect(() => {
    if (wanted === null || isDemo) return;
    setWorkOpen(false);
    goToCard(wanted);
    onShown?.();
  });

  // Exactly one card is in the Tab order. Arrow keys move between them.
  const currentIndex = Math.max(
    0,
    cards.findIndex(({ id }) => id === current),
  );

  function onKeyDown(event: KeyboardEvent<HTMLLIElement>, index: number) {
    // Arrow keys pressed inside a card's buttons belong to the button.
    if (event.target !== event.currentTarget || !isArrowKey(event.key)) return;
    event.preventDefault();
    if (!list.current) return;
    const next = nextIndex(
      event.key,
      index,
      cards.length,
      shownColumns(list.current),
    );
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
        onColumnsChange={setColumns}
        isWorkOpen={isWorkOpen}
        onToggleWork={() => setWorkOpen((open) => !open)}
        workButton={workButton}
      />
      {notice}
      {isWorkOpen && !isDemo && (
        // Takes no room, so the cards behind it stay where they are.
        <div className="relative z-5 h-0">
          <div
            ref={workPanel}
            tabIndex={-1}
            className="absolute top-1 right-(--deck-gap) flex max-h-[calc(100vh-5rem)] max-w-[calc(100vw-1rem)] outline-none"
          >
            <MyWork
              sessions={sessions}
              onClose={closeWork}
              onGoToAgent={goToCard}
            />
          </div>
        </div>
      )}
      {/* These sit on main, not the list, because the list goes away when the
          last card closes and would never report that the pointer left. */}
      <main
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
            <EmptyState onTryDemo={onTryDemo} />
          ) : (
            <ul
              ref={list}
              aria-label="Sessions"
              className={`grid auto-rows-(--card-height) gap-(--deck-gap) ${columnClasses[columns]}`}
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
                  <Card session={session} onClose={(id) => close(id, index)} />
                </li>
              ))}
            </ul>
          )}
        </DetailsContext>
      </main>
    </div>
  );
}
