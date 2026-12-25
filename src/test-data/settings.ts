import type { Settings, SettingsState } from "../lib/settings";

export function settings(over: Partial<Settings> = {}): Settings {
  return {
    theme: "system",
    columns: 4,
    agents: ["claude", "claudeDesktop", "codex", "codexDesktop"],
    repoFolders: [],
    githubOrgs: [],
    issuePrompt: "Implement {url}",
    pullRequestPrompt: "Continue {url}",
    terminal: null,
    terminalCommand: null,
    openFilesWith: null,
    ...over,
  };
}

/** Stands in for the settings in Rust. Pass `answer` to a mock of the IPC. */
export function fakeSettings(over: Partial<Settings> = {}) {
  let state: SettingsState = { settings: settings(over), problem: null };
  let send: (state: SettingsState) => void = () => {};
  const calls: [string, unknown][] = [];
  const refusals = new Map<string, string>();
  const added = new Set<string>();
  /** Installing goes well, but nothing is there afterwards. */
  let isLost = false;

  function answer(command: string, args: unknown): unknown {
    calls.push([command, args]);
    const refusal = refusals.get(command);
    if (refusal !== undefined) return Promise.reject(refusal);
    switch (command) {
      case "watch_settings": {
        const { output } = args as { output: { id: number } };
        let index = 0;
        send = (next) => {
          const run = Reflect.get(window, "__TAURI_INTERNALS__").runCallback;
          run(output.id, { message: next, index });
          index += 1;
        };
        send(state);
        return null;
      }
      case "get_repo_folders":
        return state.settings.repoFolders.map((folder) => ({
          folder,
          count: 2,
          problem: null,
        }));
      case "add_repo_folder":
        edit({ repoFolders: [...state.settings.repoFolders, "/code"] });
        return true;
      case "get_terminals":
        return [
          { id: "ghostty", name: "Ghostty" },
          { id: "terminal", name: "Terminal" },
        ];
      case "get_agents":
        return ["claude", "claudeDesktop", "codex"];
      case "get_file_apps":
        return [
          { id: "a.one", name: "One" },
          { id: "b.two", name: "Two" },
        ];
      case "get_tools":
        return [
          {
            id: "claude",
            isFound: true,
            about: "Version 2.1.358",
            note: null,
            command: null,
            canInstall: false,
          },
          ...["claudeDesktop", "codex"].map((id) => ({
            id,
            isFound: true,
            about: null,
            note: null,
            command: null,
            canInstall: false,
          })),
          ...["codexDesktop", "tmux"].map((id) => ({
            id,
            isFound: added.has(id),
            about: null,
            note: null,
            command: null,
            canInstall: !added.has(id),
          })),
        ];
      case "install_tool":
        if (!isLost) added.add((args as { tool: string }).tool);
        return null;
      default:
        return null;
    }
  }

  /** As if the file was changed. */
  function edit(change: Partial<Settings>, problem: string | null = null) {
    state = { settings: { ...state.settings, ...change }, problem };
    send(state);
  }

  return {
    answer,
    edit,
    loseInstalls: () => {
      isLost = true;
    },
    refuse: (command: string, why: string | null) => {
      if (why === null) refusals.delete(command);
      else refusals.set(command, why);
    },
    of: (command: string) =>
      calls.filter(([name]) => name === command).map(([, args]) => args),
  };
}
