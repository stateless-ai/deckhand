/** One on each line, without empty lines and repeats. */
export function linesOf(text: string): string[] {
  const lines = text.split("\n").map((line) => line.trim());
  return [...new Set(lines)].filter((line) => line !== "");
}

/** Whole minutes, or null when it is something else. */
export function minutesOf(text: string): number | null {
  const digits = text.trim();
  return /^\d{1,5}$/.test(digits) ? Number(digits) : null;
}

/** Null when nothing is written, so that the usual applies. */
export function orNull(text: string): string | null {
  const trimmed = text.trim();
  return trimmed === "" ? null : trimmed;
}
