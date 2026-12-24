/** The title of a card. A click on it opens the whole conversation. */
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
  return (
    <h2
      className={`truncate font-semibold text-title ${className}`}
      title={path}
    >
      {onRead === null ? (
        title
      ) : (
        <button
          type="button"
          title={`Read the conversation\n${path}`}
          onClick={onRead}
          className="max-w-full truncate rounded-card text-left align-bottom hover:underline"
        >
          {title}
        </button>
      )}
    </h2>
  );
}
