import {
  type FocusEvent,
  type KeyboardEvent,
  useCallback,
  useRef,
  useState,
} from "react";
import { DetailsContext } from "../../components/HoverLink";
import type { Session } from "../../lib/session";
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
  onClose,
  onTryDemo,
  onLeaveDemo,
}: {
  sessions: readonly Session[];
  isDemo: boolean;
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
      />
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
