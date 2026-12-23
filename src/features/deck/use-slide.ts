import { type RefObject, useLayoutEffect, useRef } from "react";

const DURATION_MS = 220;

/**
 * Slides cards to their new places when `order` changes. Expects each child of
 * the list to carry a data-id. Does nothing when reduced motion is on or
 * the window cannot be seen.
 */
export function useSlide(
  list: RefObject<HTMLElement | null>,
  order: string,
): void {
  const last = useRef({ order, places: new Map<string, DOMRect>() });

  useLayoutEffect(() => {
    if (!list.current) return;
    const moved = last.current.order !== order;
    // A covered window stops drawing, so a slide would freeze halfway.
    const still =
      document.hidden ||
      window.matchMedia?.("(prefers-reduced-motion: reduce)").matches;
    const places = new Map<string, DOMRect>();
    for (const card of list.current.children) {
      const id = card.getAttribute("data-id");
      if (id === null) continue;
      const to = card.getBoundingClientRect();
      const from = last.current.places.get(id);
      places.set(id, to);
      if (!moved || still || !from) continue;
      const x = from.left - to.left;
      const y = from.top - to.top;
      if (x === 0 && y === 0) continue;
      card.animate(
        [{ transform: `translate(${x}px, ${y}px)` }, { transform: "none" }],
        { duration: DURATION_MS, easing: "ease-out" },
      );
    }
    last.current = { order, places };
  });
}
