import { ForwardIcon } from "../../../components/icons";
import { useTooltip } from "../../../components/use-tooltip";

/** The title of a card. A click on it opens the whole conversation, and an
 * arrow behind it shows that. */
export function CardTitle({
  title,
  path,
  className,
  onRead,
}: {
  title: string;
  path: string;
  className: string;
  /** Null when there is no conversation to read. */
  onRead: (() => void) | null;
}) {
  const look = `truncate font-semibold text-title ${className}`;
  if (onRead === null) {
    return (
      <h2 className={look} title={path}>
        {title}
      </h2>
    );
  }
  return (
    <h2 className={look}>
      <TitleButton title={title} path={path} onRead={onRead} />
    </h2>
  );
}

function TitleButton({
  title,
  path,
  onRead,
}: {
  title: string;
  path: string;
  onRead: () => void;
}) {
  const { anchor, watch, tooltip } = useTooltip(
    <>
      Read the conversation
      <div className="break-all text-ink-soft">{path}</div>
    </>,
  );
  return (
    <>
      <button
        {...watch}
        ref={anchor}
        type="button"
        onClick={onRead}
        className="group flex max-w-full cursor-pointer items-center rounded-card text-left"
      >
        <span className="truncate group-hover:underline">{title}</span>
        <span className="shrink-0 text-ink-soft group-hover:text-ink">
          <ForwardIcon />
        </span>
      </button>
      {tooltip}
    </>
  );
}
