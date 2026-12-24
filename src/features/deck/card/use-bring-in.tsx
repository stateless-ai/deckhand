import { type ReactNode, useEffect, useRef, useState } from "react";
import { IconButton } from "../../../components/IconButton";
import { BringInIcon } from "../../../components/icons";
import { problemFrom } from "../../../lib/agents";
import {
  type BringInQuestion,
  bringIn,
  loadBringIn,
} from "../../../lib/bring-in";
import type { Session } from "../../../lib/session";
import { toolLook } from "../../../lib/tool-look";
import { choice, Message, NoticeBox } from "./NoticeBox";

const hint = "Bring into Deckhand";

/** What happens when the user says yes, as the session is now. */
function questionFor(
  { tool, status }: Session,
  { leftOut, asks }: BringInQuestion,
): string {
  const parts = [
    `Move this conversation into Deckhand? ${toolLook[tool].label} restarts there and goes on where it was. Text you typed but did not send is lost.`,
  ];
  if (status === "working") {
    parts.push("Its current step stops, so tell it to go on afterwards.");
  } else if (status === "needs_you") {
    parts.push("What it asks now goes away, so tell it to go on afterwards.");
  }
  if (leftOut === null) {
    parts.push("Its options cannot be read, so none are taken along.");
  } else if (leftOut.length > 0) {
    parts.push(`Not taken along: ${leftOut.join(", ")}.`);
  }
  if (asks !== null) {
    parts.push(`macOS may ask whether Deckhand may control ${asks}.`);
  }
  return parts.join(" ");
}

type State =
  | { kind: "asked" | "moving"; question: BringInQuestion }
  | { kind: "problem"; message: string };

/** The button that moves a session from a terminal into Deckhand. */
export function useBringIn(
  session: Session,
  onBroughtIn: (agent: string) => void,
): { button: ReactNode; notice: ReactNode } {
  const { id, title, agent, place } = session;
  const [state, setState] = useState<State | null>(null);
  const isBusy = useRef(false);
  const isGone = useRef(false);
  useEffect(() => {
    isGone.current = false;
    return () => {
      isGone.current = true;
    };
  }, []);

  async function attempt(work: () => Promise<State | null>) {
    if (isBusy.current) return;
    isBusy.current = true;
    let next: State | null;
    try {
      next = await work();
    } catch (error) {
      next = { kind: "problem", message: problemFrom(error) };
    }
    isBusy.current = false;
    if (!isGone.current) setState(next);
  }

  const ask = () =>
    attempt(async () => ({ kind: "asked", question: await loadBringIn(id) }));

  const move = (question: BringInQuestion) =>
    attempt(async () => {
      setState({ kind: "moving", question });
      // This card makes way for the agent's before the answer is here.
      onBroughtIn(await bringIn(id));
      return null;
    });

  const isInTerminal =
    agent === null &&
    place !== null &&
    place.kind !== "claude" &&
    place.kind !== "codex";

  return {
    button: isInTerminal && (
      <IconButton
        label={`${hint}: ${title}`}
        hint={hint}
        aria-disabled={state?.kind === "moving"}
        onClick={ask}
      >
        <BringInIcon />
      </IconButton>
    ),
    notice: state !== null && (
      <NoticeBox
        isProblem={state.kind === "problem"}
        close={
          state.kind === "moving"
            ? null
            : state.kind === "problem"
              ? "OK"
              : "Cancel"
        }
        onClose={() => setState(null)}
      >
        {state.kind === "problem" ? (
          <Message isProblem text={state.message} />
        ) : (
          <>
            <Message text={questionFor(session, state.question)} />
            <button
              type="button"
              aria-disabled={state.kind === "moving"}
              onClick={() => move(state.question)}
              className={choice}
            >
              {state.kind === "moving" ? "Moving…" : "Move"}
            </button>
          </>
        )}
      </NoticeBox>
    ),
  };
}
