import {
  type FocusEvent,
  type ReactNode,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { createPortal } from "react-dom";

const EDGE = 8;
const GAP = 4;

/** Words that show at once when a button is pointed at. The button gets
 * `anchor` as its ref and the handlers in `watch`, and `tooltip` goes beside it. */
export function useTooltip(words: ReactNode) {
  const [isOpen, setIsOpen] = useState(false);
  const anchor = useRef<HTMLButtonElement>(null);
  const tip = useRef<HTMLDivElement>(null);

  // Below the button and inside the window, whatever the words are now.
  useLayoutEffect(() => {
    if (!isOpen || !anchor.current || !tip.current) return;
    const from = anchor.current.getBoundingClientRect();
    const size = tip.current.getBoundingClientRect();
    const middle = from.left + from.width / 2 - size.width / 2;
    const right = window.innerWidth - size.width - EDGE;
    const below = from.bottom + GAP;
    const fits = below + size.height <= window.innerHeight - EDGE;
    const top = fits ? below : from.top - GAP - size.height;
    tip.current.style.left = `${Math.max(EDGE, Math.min(middle, right))}px`;
    tip.current.style.top = `${top}px`;
  });

  useEffect(() => {
    if (!isOpen) return;
    const close = () => setIsOpen(false);
    const onKeyDown = ({ key }: KeyboardEvent) => {
      if (key === "Escape") close();
    };
    window.addEventListener("keydown", onKeyDown);
    window.addEventListener("scroll", close, true);
    window.addEventListener("blur", close);
    return () => {
      window.removeEventListener("keydown", onKeyDown);
      window.removeEventListener("scroll", close, true);
      window.removeEventListener("blur", close);
    };
  }, [isOpen]);

  const tooltip =
    isOpen &&
    createPortal(
      <div
        ref={tip}
        role="tooltip"
        className="pointer-events-none fixed top-0 left-0 z-30 max-w-[calc(100vw-1rem)] rounded-card border border-line bg-card px-2 py-1 text-small text-ink shadow-xl"
      >
        {words}
      </div>,
      document.body,
    );
  const watch = {
    onPointerEnter: () => setIsOpen(true),
    onPointerLeave: () => setIsOpen(false),
    onFocus: (event: FocusEvent<HTMLButtonElement>) => {
      if (event.target.matches(":focus-visible")) setIsOpen(true);
    },
    onBlur: () => setIsOpen(false),
  };
  return { anchor, watch, tooltip };
}
