import type { Entry, Page } from "../../lib/details";

/** The part of a conversation the window has. Its entries follow each other
 * without a hole. */
export type Shown = {
  edition: number;
  entries: Entry[];
};

/** Takes over new and changed entries. */
export function withUpdate(shown: Shown | null, { edition, entries }: Page) {
  if (shown === null || shown.edition !== edition) return { edition, entries };
  if (entries.length === 0) return shown;
  const first = shown.entries[0]?.id ?? entries[0]?.id ?? 0;
  const next = [...shown.entries];
  for (const entry of entries) {
    // One that is not shown yet comes with the older ones.
    if (entry.id >= first) next[entry.id - first] = entry;
  }
  return { edition, entries: next };
}

/** Puts older entries in front. */
export function withOlder(shown: Shown, { edition, entries }: Page): Shown {
  const first = shown.entries[0]?.id;
  const last = entries[entries.length - 1]?.id;
  // An answer from before everything was read anew does not fit any more.
  const fits = edition === shown.edition && last !== undefined;
  if (!fits || first !== last + 1) return shown;
  return { edition, entries: [...entries, ...shown.entries] };
}
