import { useCallback, useEffect, useState } from "react";
import {
  changeSetting,
  type Settings,
  type SettingsState,
  watchSettings,
} from "../../lib/settings";

/** Saves one setting. Rejects with the reason when it cannot be used. */
export type Change = <Key extends keyof Settings>(
  key: Key,
  value: Settings[Key],
) => Promise<void>;

/** The settings as they are in the file now, also when it is edited by hand. */
export function useSettings(): {
  state: SettingsState | null;
  hasFailed: boolean;
  change: Change;
} {
  const [state, setState] = useState<SettingsState | null>(null);
  const [hasFailed, setHasFailed] = useState(false);

  useEffect(
    () =>
      watchSettings(
        (next) => {
          setState(next);
          setHasFailed(false);
        },
        (error) => {
          console.error("The settings could not be read", error);
          setHasFailed(true);
        },
      ),
    [],
  );

  const change = useCallback<Change>(async (key, value) => {
    await changeSetting(key, value);
    // The file says so too, a moment later.
    setState(
      (now) => now && { ...now, settings: { ...now.settings, [key]: value } },
    );
  }, []);

  return { state, hasFailed, change };
}
