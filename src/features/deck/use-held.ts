import { useState } from "react";

/**
 * Returns `value`, but keeps showing the last one while `held` is true.
 * The deck uses it so cards do not move under the pointer.
 */
export function useHeld<T>(value: T, held: boolean): T {
  const [shown, setShown] = useState(value);
  if (!held && !Object.is(shown, value)) setShown(value);
  return held ? shown : value;
}
