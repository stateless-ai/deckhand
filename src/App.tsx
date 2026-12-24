import { useEffect, useState } from "react";
import { Deck } from "./features/deck/Deck";
import { Setup } from "./features/setup/Setup";
import { cardOf, problemFrom } from "./lib/agents";
import { watchClickedAlerts } from "./lib/alerts";
import {
  closeSession,
  type DeckState,
  leaveDemo,
  startDemo,
  watchDeck,
} from "./lib/deck-bridge";
import {
  type ColumnCount,
  changeSetting,
  finishSetup,
  openSettings,
  takeOverTheme,
} from "./lib/settings";

export function App() {
  const [deck, setDeck] = useState<DeckState>({
    isDemo: false,
    sessions: [],
    problems: [],
    terminal: null,
    columns: 4,
    needsSetup: false,
    waitsForCodex: false,
  });
  const [failed, setFailed] = useState(false);
  const [wanted, setWanted] = useState<string | null>(null);
  /** What the user asked for and did not get. */
  const [problem, setProblem] = useState<string | null>(null);
  /** Shown at once, before it is saved. */
  const [chosen, setChosen] = useState<ColumnCount | null>(null);

  async function attempt(work: Promise<void>) {
    setProblem(null);
    try {
      await work;
    } catch (error) {
      setProblem(problemFrom(error));
    }
  }

  async function changeColumns(columns: ColumnCount) {
    setChosen(columns);
    await attempt(changeSetting("columns", columns));
    // Unless the user has chosen again meanwhile.
    setChosen((now) => (now === columns ? null : now));
  }

  function fail(error: unknown) {
    console.error("The deck could not be updated", error);
    setFailed(true);
  }

  useEffect(
    () =>
      watchDeck(
        (next) => {
          setDeck(next);
          setFailed(false);
        },
        (error) => {
          console.error("The deck could not be read", error);
          setFailed(true);
        },
      ),
    [],
  );

  useEffect(() => {
    takeOverTheme().catch((error: unknown) => {
      // It is tried again at the next start.
      console.error("The earlier look was not taken over", error);
    });
  }, []);

  useEffect(
    () =>
      watchClickedAlerts(setWanted, (error) => {
        console.error("A clicked alert does not open its card", error);
      }),
    [],
  );

  return (
    <>
      {failed && (
        <p role="alert" className="bg-card p-2 text-body text-error">
          Something went wrong, so the cards may be out of date. Restarting the
          app usually helps.
        </p>
      )}
      {[...deck.problems, ...(problem === null ? [] : [problem])].map(
        (text) => (
          <p
            key={text}
            role="alert"
            className="bg-card p-2 text-body text-error"
          >
            {text}
          </p>
        ),
      )}
      {deck.waitsForCodex && !deck.needsSetup && (
        <p role="status" className="bg-card p-2 text-body">
          Codex is waiting for your OK. Start codex, choose “Trust all and
          continue” and send it any message.
        </p>
      )}
      {deck.needsSetup && !deck.isDemo ? (
        <Setup
          cards={deck.sessions.map(({ id }) => id)}
          waitsForCodex={deck.waitsForCodex}
          onTryDemo={() => {
            startDemo().catch(fail);
          }}
          onStarted={(agent) => setWanted(cardOf(agent))}
          onFinish={() => attempt(finishSetup())}
        />
      ) : (
        <Deck
          sessions={deck.sessions}
          isDemo={deck.isDemo}
          terminal={deck.terminal}
          columns={chosen ?? deck.columns}
          onColumnsChange={changeColumns}
          onSettings={() => attempt(openSettings())}
          wanted={wanted}
          onShown={() => setWanted(null)}
          onClose={(id) => {
            closeSession(id).catch(fail);
          }}
          onTryDemo={() => {
            startDemo().catch(fail);
          }}
          onLeaveDemo={() => {
            leaveDemo().catch(fail);
          }}
        />
      )}
    </>
  );
}
