import type { Session, Status } from "./session";

/** Group number for each status, lowest first. The last group mixes starting, quiet and lost. */
const groupOf: Record<Status, number> = {
  needs_you: 0,
  error: 1,
  working: 2,
  finished: 3,
  starting: 4,
  quiet: 4,
  lost: 4,
};

/** Puts sessions in deck order. previousOrder holds the ids in the order last shown. */
export function sortSessions(
  sessions: readonly Session[],
  previousOrder: readonly string[],
): Session[] {
  const position = new Map<string, number>();
  previousOrder.forEach((id, index) => {
    position.set(id, index);
  });

  return [...sessions].sort((a, b) => {
    const groupA = groupOf[a.status];
    const groupB = groupOf[b.status];
    if (groupA !== groupB) return groupA - groupB;

    if (a.status === "needs_you") {
      const sinceA = a.needsYouSince;
      const sinceB = b.needsYouSince;
      const aNull = sinceA === null;
      const bNull = sinceB === null;
      if (aNull !== bNull) return aNull ? 1 : -1;
      if (!aNull && !bNull && sinceA !== sinceB) return sinceA - sinceB;
      // Equal times (or both null): fall through to previousOrder.
    }

    const posA = position.get(a.id);
    const posB = position.get(b.id);
    const aKnown = posA !== undefined;
    const bKnown = posB !== undefined;
    if (aKnown !== bKnown) return aKnown ? -1 : 1;
    if (posA !== undefined && posB !== undefined) return posA - posB;
    if (a.startedAt !== b.startedAt) return a.startedAt - b.startedAt;
    return a.id < b.id ? -1 : a.id > b.id ? 1 : 0;
  });
}
