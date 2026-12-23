import { useCallback, useEffect, useRef, useState } from "react";

/** How long a resting pointer keeps cards in place. */
export const REST_MS = 3_000;

/**
 * True while the pointer is moving over an area, and for a moment after. A
 * pointer left lying there must not stop cards from moving for good.
 */
export function usePointerHold() {
  const [held, setHeld] = useState(false);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);

  const release = useCallback(() => {
    clearTimeout(timer.current);
    setHeld(false);
  }, []);

  const hold = useCallback(() => {
    clearTimeout(timer.current);
    timer.current = setTimeout(() => setHeld(false), REST_MS);
    setHeld(true);
  }, []);

  useEffect(() => () => clearTimeout(timer.current), []);

  return { held, hold, release };
}
