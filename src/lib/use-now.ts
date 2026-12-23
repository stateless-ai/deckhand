import { useSyncExternalStore } from "react";

const TICK_MS = 10_000;

const listeners = new Set<() => void>();
let timer: ReturnType<typeof setInterval> | undefined;
let now = Date.now();

function tick() {
  now = Date.now();
  for (const listener of listeners) listener();
}

function subscribe(listener: () => void) {
  if (listeners.size === 0) {
    now = Date.now();
    timer = setInterval(tick, TICK_MS);
  }
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
    if (listeners.size === 0) clearInterval(timer);
  };
}

/**
 * Runs `read` against one shared clock. The component redraws only when the
 * result changes, so a label like "12m" redraws once a minute, not every tick.
 */
export function useNow<T extends string | number | boolean>(
  read: (now: number) => T,
): T {
  return useSyncExternalStore(subscribe, () => read(now));
}
