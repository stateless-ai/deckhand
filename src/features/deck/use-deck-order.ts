import { useState } from "react";
import { sortSessions } from "../../lib/order";
import type { Session } from "../../lib/session";

const idsOf = (sessions: readonly Session[]) => sessions.map(({ id }) => id);

const sameOrder = (a: readonly string[], b: readonly string[]) =>
  a.length === b.length && a.every((id, index) => id === b[index]);

/**
 * Returns the sessions in deck order. While `held` is true, cards keep their
 * places so nothing moves under the pointer: closed ones leave and new ones
 * join at the end. The deck catches up when `held` ends.
 */
export function useDeckOrder(
  sessions: readonly Session[],
  held: boolean,
): Session[] {
  const [order, setOrder] = useState(() => idsOf(sortSessions(sessions, [])));

  if (!held) {
    const sorted = sortSessions(sessions, order);
    const next = idsOf(sorted);
    if (!sameOrder(next, order)) setOrder(next);
    return sorted;
  }

  const byId = new Map(sessions.map((session) => [session.id, session]));
  const known = order.flatMap((id) => byId.get(id) ?? []);
  const knownIds = new Set(order);
  return [...known, ...sessions.filter(({ id }) => !knownIds.has(id))];
}
