import type { Place } from "../../../lib/session";

/** What the button on a card says. Null when there is nowhere to go. */
export function placeWords(input: {
  /** Set for sessions outside Deckhand, null when it is not known. */
  place: Place | null;
  /** True when the agent runs in Deckhand. */
  isAgent: boolean;
  /** The app that shows the agent in a window of its own, or null. */
  outside: string | null;
  /** The terminal the user chose, or null when none was chosen yet. */
  terminal: string | null;
}): string | null {
  const { place, isAgent, outside, terminal } = input;
  if (isAgent) {
    if (outside !== null) {
      return `Go to terminal (${outside})`;
    }
    if (terminal !== null) {
      return `Pop out into ${terminal}`;
    }
    return "Pop out";
  }
  if (place === null) {
    return null;
  }
  if (place.kind === "terminal") {
    return `Go to terminal (${place.app})`;
  }
  if (place.kind === "claude") {
    return "Open in Claude";
  }
  if (place.kind === "codex") {
    return "Open in Codex";
  }
  return `Go to ${place.app}`;
}
