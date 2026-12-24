import { memo, useEffect, useLayoutEffect, useRef, useState } from "react";
import type { Entry } from "../../lib/details";
import type { Shown } from "./conversation";
import { ReplyText } from "./ReplyText";
import { Step } from "./Step";

/** This close to the end still counts as reading the newest. */
const NEAR = 40;

/** Older entries are loaded before the user reaches the top. */
const EARLY = 600;

const Row = memo(function Row({
  entry,
  isActive,
}: {
  entry: Entry;
  isActive: boolean;
}) {
  switch (entry.kind) {
    case "prompt":
      return (
        <div
          dir="auto"
          className="whitespace-pre-wrap break-words rounded-card border-focus border-l-3 bg-card px-3 py-2 text-body"
        >
          <span className="sr-only">You: </span>
          {entry.text}
        </div>
      );
    case "reply":
      return <ReplyText text={entry.text} />;
    case "note":
      return (
        <p className="break-words text-center text-ink-soft text-small">
          {entry.text}
        </p>
      );
    case "step":
      return <Step entry={entry} isActive={isActive} />;
  }
});

/** The entries, newest at the bottom. Whoever reads the newest stays there, and
 * nobody else is moved. */
export function Timeline({
  shown,
  isActive,
  onOlder,
}: {
  shown: Shown;
  /** The session still works. */
  isActive: boolean;
  /** Called when the user comes near the top. */
  onOlder: () => void;
}) {
  const box = useRef<HTMLElement>(null);
  const isAtEnd = useRef(true);
  const before = useRef<{ edition: number; first: number; last: number }>(null);
  const height = useRef(0);
  const [hasNews, setHasNews] = useState(false);
  const { edition, entries } = shown;
  const first = entries[0]?.id ?? 0;
  const last = entries[entries.length - 1]?.id ?? -1;

  function look() {
    const at = box.current;
    if (!at) return;
    isAtEnd.current = at.scrollHeight - at.scrollTop - at.clientHeight < NEAR;
    height.current = at.scrollHeight;
    if (isAtEnd.current) setHasNews(false);
    if (at.scrollTop < EARLY && first > 0) onOlder();
  }

  function goToEnd() {
    const at = box.current;
    if (at) at.scrollTop = at.scrollHeight;
  }

  useLayoutEffect(() => {
    const at = box.current;
    const was = before.current;
    before.current = { edition, first, last };
    if (!at) return;
    if (was === null || was.edition !== edition) {
      at.scrollTop = at.scrollHeight;
      isAtEnd.current = true;
      setHasNews(false);
    } else if (first < was.first) {
      // Older ones came in above, so what the user reads moves down with them.
      at.scrollTop += at.scrollHeight - height.current;
    } else if (isAtEnd.current) {
      at.scrollTop = at.scrollHeight;
    } else if (last > was.last) {
      setHasNews(true);
    }
    height.current = at.scrollHeight;
  }, [edition, first, last]);

  // Also when a step is opened or the window gets another size.
  useEffect(() => {
    const at = box.current;
    const inside = at?.firstElementChild;
    if (!at || !inside) return;
    const sizes = new ResizeObserver(() => {
      height.current = at.scrollHeight;
    });
    sizes.observe(inside);
    const onResize = () => {
      if (isAtEnd.current) at.scrollTop = at.scrollHeight;
    };
    window.addEventListener("resize", onResize);
    return () => {
      sizes.disconnect();
      window.removeEventListener("resize", onResize);
    };
  }, []);

  return (
    <div className="relative min-h-0 flex-1">
      <section
        ref={box}
        aria-label="Conversation"
        // biome-ignore lint/a11y/noNoninteractiveTabindex: arrow keys scroll it
        tabIndex={0}
        className="h-full overflow-y-auto overscroll-contain [overflow-anchor:none]"
        onScroll={look}
        // An opened step can push the end away without any scrolling.
        onClick={() => requestAnimationFrame(look)}
        onKeyUp={() => requestAnimationFrame(look)}
      >
        <ol className="mx-auto flex max-w-3xl flex-col gap-3 p-4">
          {entries.map((entry, index) => (
            <li
              key={`${edition}-${entry.id}`}
              // Steps that follow each other sit close together.
              className={
                entry.kind === "step" && entries[index - 1]?.kind === "step"
                  ? "-mt-2.5"
                  : undefined
              }
            >
              <Row entry={entry} isActive={isActive} />
            </li>
          ))}
        </ol>
      </section>
      {hasNews && (
        <button
          type="button"
          onClick={goToEnd}
          className="-translate-x-1/2 absolute bottom-3 left-1/2 rounded-full bg-working px-3 py-1 font-semibold text-on-status text-small shadow-xl"
        >
          New activity ↓
        </button>
      )}
    </div>
  );
}
