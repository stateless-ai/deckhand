export type ArrowKey = "ArrowLeft" | "ArrowRight" | "ArrowUp" | "ArrowDown";

export function isArrowKey(key: string): key is ArrowKey {
  return /^Arrow(Left|Right|Up|Down)$/.test(key);
}

/** The card an arrow key leads to. Stays put at the edges of the grid. */
export function nextIndex(
  key: ArrowKey,
  index: number,
  count: number,
  columns: number,
): number {
  const step = {
    ArrowLeft: -1,
    ArrowRight: 1,
    ArrowUp: -columns,
    ArrowDown: columns,
  }[key];
  const next = index + step;
  if (next >= 0 && next < count) return next;
  // The last row can be short. Going down into the gap lands on the last card.
  const lastRow = Math.floor((count - 1) / columns);
  const isAboveLastRow = Math.floor(index / columns) < lastRow;
  return key === "ArrowDown" && isAboveLastRow ? count - 1 : index;
}
