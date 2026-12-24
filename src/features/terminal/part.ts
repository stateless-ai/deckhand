/**
 * Which rows to show of a screen that is taller than its card: the first of
 * them. Usually the last rows, where agents show the prompt and what is new.
 *
 * An agent with little to show has its text at the top and its prompt at the
 * bottom, with nothing in between. Then the text counts, unless someone types.
 */
export function firstRow(
  /** For every row whether there is anything in it. */
  hasText: readonly boolean[],
  /** How many rows the card has room for. */
  room: number,
  isTyping: boolean,
): number {
  const last = Math.max(0, hasText.length - room);
  if (last === 0 || isTyping) return last;
  const upperHalf = hasText.slice(last, last + Math.ceil(room / 2));
  if (upperHalf.includes(true)) return last;
  const newest = hasText.slice(0, last).lastIndexOf(true);
  return newest === -1 ? last : Math.max(0, newest + 1 - room);
}

/**
 * How far to scroll sideways, in cells, so that the cursor is in view. Goes
 * back to the start of the lines as soon as the cursor fits there.
 */
export function firstColumn(cursor: number, room: number): number {
  // Some room to see what comes next.
  const margin = Math.min(8, Math.floor(room / 4));
  return Math.max(0, cursor + margin - room);
}
