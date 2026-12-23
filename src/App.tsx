import { useState } from "react";
import { demoSessions } from "./demo/sessions";
import { Deck } from "./features/deck/Deck";
import type { Session } from "./lib/session";

export function App() {
  // Null until demo mode starts. Real sessions arrive in slice 3.
  const [demo, setDemo] = useState<Session[] | null>(null);
  return (
    <Deck
      sessions={demo ?? []}
      isDemo={demo !== null}
      onClose={(id) =>
        setDemo((all) => all?.filter((session) => session.id !== id) ?? null)
      }
      onTryDemo={() => setDemo(demoSessions(Date.now()))}
    />
  );
}
