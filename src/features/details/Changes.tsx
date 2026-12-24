import type { Opened } from "../../lib/details";
import { type NumberedLine, numbered } from "./lines";

const looks: Record<NumberedLine["kind"], { sign: string; color: string }> = {
  added: { sign: "+", color: "bg-finished/15" },
  removed: { sign: "−", color: "bg-error/15" },
  same: { sign: "", color: "" },
  remark: { sign: "", color: "text-ink-soft italic" },
};

const number = "select-none px-1.5 text-right text-ink-faint tabular-nums";

/** What happened to one file, with the numbers of the lines. */
export function Changes({ file }: { file: Opened["files"][number] }) {
  return (
    <figure className="overflow-hidden rounded-card border border-line">
      <figcaption className="break-all border-line border-b bg-raised px-2 py-1 text-small">
        {file.path}
      </figcaption>
      {file.hunks.length === 0 ? (
        <p className="px-2 py-1 text-ink-soft text-small">
          The changed lines were not written down
        </p>
      ) : (
        <div className="max-h-96 overflow-auto">
          <table className="min-w-full border-collapse font-mono text-small">
            {file.hunks.map((hunk, index) => (
              <tbody
                // biome-ignore lint/suspicious/noArrayIndexKey: they never move
                key={index}
                className={index > 0 ? "border-line border-t" : undefined}
              >
                {numbered(hunk).map((line, at) => (
                  // biome-ignore lint/suspicious/noArrayIndexKey: they never move
                  <tr key={at} className={looks[line.kind].color}>
                    <td className={number}>{line.before}</td>
                    <td className={number}>{line.after}</td>
                    <td className="select-none px-1">
                      {looks[line.kind].sign}
                    </td>
                    <td className="w-full whitespace-pre pr-2">{line.text}</td>
                  </tr>
                ))}
              </tbody>
            ))}
          </table>
        </div>
      )}
    </figure>
  );
}
