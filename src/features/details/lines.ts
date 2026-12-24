import type { Opened } from "../../lib/details";

type Hunk = Opened["files"][number]["hunks"][number];

export type NumberedLine = {
  kind: "added" | "removed" | "same" | "remark";
  /** The number in the old file, if the line is in it. */
  before: number | null;
  /** The number in the new file, if the line is in it. */
  after: number | null;
  text: string;
};

/** The lines of a change, each with its place in the old and the new file. */
export function numbered({ oldStart, newStart, lines }: Hunk): NumberedLine[] {
  let before = oldStart;
  let after = newStart;
  return lines.map((line) => {
    const text = line.slice(1);
    switch (line[0]) {
      case "+":
        return { kind: "added", before: null, after: after++, text };
      case "-":
        return { kind: "removed", before: before++, after: null, text };
      case "\\":
        // Such as "\ No newline at end of file".
        return { kind: "remark", before: null, after: null, text: text.trim() };
      default:
        return { kind: "same", before: before++, after: after++, text };
    }
  });
}
