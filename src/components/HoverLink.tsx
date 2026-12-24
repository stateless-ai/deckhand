import {
  createContext,
  type FocusEvent,
  type MouseEvent,
  type ReactNode,
  useContext,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { createPortal } from "react-dom";
import { openLink } from "../lib/open-link";

const OPEN_MS = 150;
const CLOSE_MS = 150;
const EDGE = 8;
const GAP = 6;

/** Told +1 when details open and -1 when they close. */
export const DetailsContext = createContext<(change: 1 | -1) => void>(() => {});

/**
 * A link that shows details on hover or keyboard focus. The details stay open
 * while the pointer is on them, and always fit inside the window. Without an
 * address it only shows them, and without details it is just a link.
 */
export function HoverLink({
  href,
  className,
  details,
  children,
}: {
  href: string | null;
  className: string;
  details?: ReactNode;
  children: ReactNode;
}) {
  const [open, setOpen] = useState(false);
  const [failed, setFailed] = useState(false);
  const isShown = open && (failed || details !== undefined);
  const id = useId();
  const anchor = useRef<HTMLElement | null>(null);
  const panel = useRef<HTMLDivElement>(null);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const countDetails = useContext(DetailsContext);

  function openSoon(delay: number) {
    clearTimeout(timer.current);
    timer.current = setTimeout(() => setOpen(true), delay);
  }

  function closeSoon() {
    clearTimeout(timer.current);
    timer.current = setTimeout(() => setOpen(false), CLOSE_MS);
  }

  useEffect(() => () => clearTimeout(timer.current), []);

  useEffect(() => {
    if (!isShown) return;
    countDetails(1);
    const close = () => setOpen(false);
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") close();
    };
    window.addEventListener("keydown", onKeyDown);
    window.addEventListener("scroll", close, true);
    window.addEventListener("resize", close);
    return () => {
      countDetails(-1);
      window.removeEventListener("keydown", onKeyDown);
      window.removeEventListener("scroll", close, true);
      window.removeEventListener("resize", close);
    };
  }, [isShown, countDetails]);

  useLayoutEffect(() => {
    const link = anchor.current;
    const box = panel.current;
    if (!isShown || !link || !box) return;
    const place = () => {
      const from = link.getBoundingClientRect();
      const size = box.getBoundingClientRect();
      const right = window.innerWidth - size.width - EDGE;
      const below = from.bottom + GAP;
      const fitsBelow = below + size.height <= window.innerHeight - EDGE;
      const top = fitsBelow ? below : from.top - GAP - size.height;
      box.style.left = `${Math.max(EDGE, Math.min(from.left, right))}px`;
      box.style.top = `${Math.max(EDGE, top)}px`;
    };
    place();
    // Details that load after opening make the box taller.
    const grows = new ResizeObserver(place);
    grows.observe(box);
    return () => grows.disconnect();
  }, [isShown]);

  function onClick(event: MouseEvent) {
    event.preventDefault();
    if (href === null) {
      openSoon(0);
      return;
    }
    setFailed(false);
    openLink(href).catch((error: unknown) => {
      console.error("Could not open the link", error);
      setFailed(true);
      setOpen(true);
    });
  }

  const trigger = {
    ref: (element: HTMLElement | null) => {
      anchor.current = element;
    },
    className,
    "aria-describedby": isShown ? id : undefined,
    onClick,
    onPointerEnter: () => openSoon(OPEN_MS),
    onPointerLeave: closeSoon,
    onFocus: (event: FocusEvent) => {
      if (event.target.matches(":focus-visible")) openSoon(0);
    },
    onBlur: closeSoon,
  };

  return (
    <>
      {href === null ? (
        <button type="button" {...trigger}>
          {children}
        </button>
      ) : (
        <a href={href} {...trigger}>
          {children}
        </a>
      )}
      {isShown &&
        createPortal(
          <div
            ref={panel}
            id={id}
            role="tooltip"
            className="fixed top-0 left-0 z-10 w-80 max-w-[calc(100vw-1rem)] rounded-card border border-line bg-card p-3 text-body text-ink shadow-xl"
            onPointerEnter={() => clearTimeout(timer.current)}
            onPointerLeave={closeSoon}
          >
            {failed && (
              <p className="mb-2 text-error">The link could not be opened.</p>
            )}
            {details}
          </div>,
          document.body,
        )}
    </>
  );
}
