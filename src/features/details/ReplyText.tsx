import { Fragment, useMemo } from "react";
import { openWebLink } from "../../lib/open-link";
import { type Block, type Span, splitReply } from "./reply";

/** All of it is put on the page as text, so nothing in a reply can run. */
function Words({ spans }: { spans: Span[] }) {
  return spans.map((span, index) => {
    // biome-ignore lint/suspicious/noArrayIndexKey: a reply never changes
    return <Fragment key={index}>{word(span)}</Fragment>;
  });
}

function word(span: Span) {
  switch (span.kind) {
    case "bold":
      return <strong className="font-semibold">{span.text}</strong>;
    case "code":
      return (
        <code className="break-words rounded-[0.25rem] bg-raised px-1 font-mono text-[0.9em]">
          {span.text}
        </code>
      );
    case "link":
      return (
        <a
          href={span.url}
          title={span.url}
          className="break-words text-focus underline"
          onClick={(event) => {
            event.preventDefault();
            openWebLink(span.url);
          }}
        >
          {span.text}
        </a>
      );
    default:
      return span.text;
  }
}

const cell = "border border-line px-2 py-1 text-left align-top";

function Part({ block }: { block: Block }) {
  switch (block.kind) {
    case "heading":
      return (
        <h3 className="mt-1 font-semibold text-title">
          <Words spans={block.spans} />
        </h3>
      );
    case "quote":
      return (
        <blockquote className="whitespace-pre-wrap border-line border-l-2 pl-3 text-ink-soft">
          <Words spans={block.spans} />
        </blockquote>
      );
    case "list":
      return (
        <ul className="flex flex-col gap-1">
          {block.items.map((item, index) => (
            <li
              // biome-ignore lint/suspicious/noArrayIndexKey: a reply never changes
              key={index}
              className="flex gap-2"
              style={{ paddingLeft: `${item.depth * 1.25 + 0.25}rem` }}
            >
              <span className="shrink-0 text-ink-soft">{item.marker}</span>
              <span className="min-w-0 break-words">
                <Words spans={item.spans} />
              </span>
            </li>
          ))}
        </ul>
      );
    case "code":
      return (
        <pre className="overflow-x-auto rounded-card bg-raised p-2 font-mono text-small">
          {block.text}
        </pre>
      );
    case "table":
      return (
        <div className="overflow-x-auto">
          <table className="border-collapse text-small">
            <tbody>
              {block.rows.map((row, index) => (
                <tr
                  // biome-ignore lint/suspicious/noArrayIndexKey: a reply never changes
                  key={index}
                  className={index === 0 ? "bg-raised font-semibold" : ""}
                >
                  {row.map((spans, at) => (
                    // biome-ignore lint/suspicious/noArrayIndexKey: a reply never changes
                    <td key={at} className={cell}>
                      <Words spans={spans} />
                    </td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      );
    case "rule":
      return <hr className="border-line" />;
    default:
      return (
        <p className="whitespace-pre-wrap break-words">
          <Words spans={block.spans} />
        </p>
      );
  }
}

/** What Claude said, with simple formatting. */
export function ReplyText({ text }: { text: string }) {
  const blocks = useMemo(() => splitReply(text), [text]);
  return (
    <div dir="auto" className="flex flex-col gap-2 text-body">
      {blocks.map((block, index) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: a reply never changes
        <Part key={index} block={block} />
      ))}
    </div>
  );
}
