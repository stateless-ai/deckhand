import { useEffect, useState } from "react";
import { AlertsLine } from "./features/alerts/AlertsLine";
import { Deck } from "./features/deck/Deck";
import { watchClickedAlerts } from "./lib/alerts";
import {
  closeSession,
  type DeckState,
  leaveDemo,
  startDemo,
  watchDeck,
} from "./lib/deck-bridge";

export function App() {
  const [deck, setDeck] = useState<DeckState>({
    isDemo: false,
    sessions: [],
    problems: [],
  });
  const [failed, setFailed] = useState(false);
  const [wanted, setWanted] = useState<string | null>(null);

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
      {deck.problems.map((problem) => (
        <p
          key={problem}
          role="alert"
          className="bg-card p-2 text-body text-error"
        >
          {problem}
        </p>
      ))}
      <Deck
        sessions={deck.sessions}
        isDemo={deck.isDemo}
        notice={!deck.isDemo && <AlertsLine />}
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
    </>
  );
}
