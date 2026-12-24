import { useState } from "react";
import { IconButton } from "../../../components/IconButton";
import { CloseIcon, ExpandIcon, ShrinkIcon } from "../../../components/icons";
import { problemFrom, quitAgent } from "../../../lib/agents";
import { formatWait } from "../../../lib/format";
import type { Session } from "../../../lib/session";
import { agentName, toolLook } from "../../../lib/tool-look";
import { useNow } from "../../../lib/use-now";
import { AgentBody } from "./AgentBody";
import { CardTitle } from "./CardTitle";
import { Chips } from "./Chips";
import { Message, NoticeBox } from "./NoticeBox";
import { QuitQuestion } from "./QuitQuestion";
import { StatusBadge } from "./StatusBadge";
import { SubagentList } from "./SubagentList";
import { useBringIn } from "./use-bring-in";
import { useGoTo } from "./use-go-to";

function UpdatedAge({ at }: { at: number }) {
  const age = useNow((now) => formatWait(now - at));
  return <span className="text-small text-ink-soft">{age} ago</span>;
}

export function Card(props: {
  session: Session;
  /** Where agents open outside Deckhand, or null when nothing was chosen. */
  terminal?: string | null;
  isExpanded?: boolean;
  onExpand?: (isExpanded: boolean) => void;
  /** The keyboard should go back from the terminal to the card. */
  onLeaveTerminal?: () => void;
  /** Something to know about this card, until the user has read it. */
  note?: string | null;
  onNoteRead?: () => void;
  /** The session on this card is now this agent. */
  onBroughtIn?: (agent: string) => void;
  /** Opens the whole conversation. Null when there is none to read. */
  onRead?: (() => void) | null;
  onClose: (id: string) => void;
}) {
  const { session, onClose, isExpanded = false, onExpand } = props;
  const { onLeaveTerminal = () => {}, terminal = null } = props;
  const { note = null, onNoteRead = () => {} } = props;
  const { onBroughtIn = () => {}, onRead = null } = props;
  const goTo = useGoTo(session, terminal);
  const bringIn = useBringIn(session, onBroughtIn);
  const [quitting, setQuitting] = useState<"no" | "asked" | "yes">("no");
  const [problem, setProblem] = useState<string | null>(null);
  const {
    id,
    tool,
    model,
    title,
    path,
    branch,
    status,
    reason,
    needsYouSince,
    message,
    agent,
    subagents,
    pullRequest,
    issue,
    git,
    githubAsOf,
    updatedAt,
  } = session;

  const segments = path.split("/");
  const folder = segments[segments.length - 1] || path;
  const dimmed = status === "quiet" || status === "lost";
  // Subagents need room too, so the message gives some up.
  const clamp = subagents.length > 0 ? "line-clamp-2" : "line-clamp-4";
  const reasonColor =
    status === "needs_you"
      ? "text-needs-you"
      : status === "error"
        ? "text-error"
        : "text-ink-soft";

  const closeWords =
    agent === null || agent.hasEnded ? "Remove card" : "Quit agent";

  function quit(agentId: string) {
    if (quitting === "yes") return;
    setQuitting("yes");
    setProblem(null);
    // The card leaves by itself when the agent has quit.
    quitAgent(agentId).catch((error: unknown) => {
      setProblem(problemFrom(error));
      setQuitting("no");
    });
  }

  function close() {
    if (agent === null) onClose(id);
    else if (agent.hasEnded) quit(agent.id);
    else setQuitting((now) => (now === "no" ? "asked" : now));
  }

  return (
    <article
      aria-label={title}
      className="flex h-full flex-col overflow-hidden rounded-session border border-line bg-card p-(--card-pad)"
    >
      <div className="flex min-w-0 items-center gap-2">
        <span
          className={`shrink-0 font-semibold text-body ${toolLook[tool].color}`}
        >
          {agentName(tool, session.place)}
        </span>
        {model !== null && (
          <span className="min-w-0 truncate text-small text-ink-soft">
            {model}
          </span>
        )}
        <span className="ml-auto flex shrink-0 items-center gap-1">
          <StatusBadge status={status} needsYouSince={needsYouSince} />
          {agent !== null && onExpand && (
            <IconButton
              label={isExpanded ? "Shrink" : "Expand"}
              aria-expanded={isExpanded}
              onClick={() => onExpand(!isExpanded)}
            >
              {isExpanded ? <ShrinkIcon /> : <ExpandIcon />}
            </IconButton>
          )}
          {bringIn.button}
          {goTo.button}
          <IconButton
            label={`${closeWords}: ${title}`}
            hint={closeWords}
            onClick={close}
          >
            <CloseIcon />
          </IconButton>
        </span>
      </div>
      {bringIn.notice}
      {goTo.notice}
      {note !== null && (
        <NoticeBox close="OK" onClose={onNoteRead}>
          <Message text={note} />
        </NoticeBox>
      )}

      {agent !== null ? (
        <AgentBody
          agent={agent.id}
          outside={agent.outside}
          title={title}
          path={path}
          folder={folder}
          reason={reason}
          reasonColor={reasonColor}
          problem={problem}
          question={
            quitting !== "no" &&
            !agent.hasEnded && (
              <QuitQuestion
                title={title}
                isQuitting={quitting === "yes"}
                onQuit={() => quit(agent.id)}
                onCancel={() => setQuitting("no")}
              />
            )
          }
          onLeaveTerminal={onLeaveTerminal}
          onRead={onRead}
        />
      ) : (
        <>
          <CardTitle
            title={title}
            path={path}
            className="mt-2 shrink-0"
            onRead={onRead}
          />
          <div className="shrink-0 truncate text-small text-ink-soft">
            {folder}
          </div>

          {reason !== null && (
            <p className={`mt-1 shrink-0 truncate text-body ${reasonColor}`}>
              {reason}
            </p>
          )}

          <div
            className={`mt-2 min-h-0 flex-1 overflow-hidden ${dimmed ? "opacity-75" : ""}`}
          >
            {message !== null ? (
              <div
                dir="auto"
                className={`${clamp} max-h-[round(down,100%,1lh)] break-words text-body`}
              >
                {message}
              </div>
            ) : (
              <div className="text-body text-ink-soft">
                {status === "starting"
                  ? "Nothing asked yet"
                  : "No messages yet"}
              </div>
            )}
          </div>

          {subagents.length > 0 && (
            <div className="mt-2 max-h-1/2 shrink-0 overflow-y-auto">
              <SubagentList subagents={subagents} />
            </div>
          )}
        </>
      )}

      <div className="mt-2 flex min-w-0 shrink-0 items-center gap-2">
        <Chips
          pullRequest={pullRequest}
          branch={branch}
          issue={issue}
          git={git}
          githubAsOf={githubAsOf}
        />
        <span className="ml-auto shrink-0">
          <UpdatedAge at={updatedAt} />
        </span>
      </div>
    </article>
  );
}
