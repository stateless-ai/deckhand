import type { Settings, SettingsState, ToolsState } from "../lib/settings";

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
  let sendTools: (state: ToolsState) => void = () => {};
  let installs: ToolsState["installs"] = {};
  const calls: [string, unknown][] = [];
  const refusals = new Map<string, string>();
  const added = new Set<string>();
  /** Why installing fails. */
  let failure: string | null = null;

  function sender<State>(args: unknown): (state: State) => void {
    const { output } = args as { output: { id: number } };
    let index = 0;
    return (message) => {
      const run = Reflect.get(window, "__TAURI_INTERNALS__").runCallback;
      run(output.id, { message, index });
      index += 1;
    };
  }

  const known = ["claude", "claudeDesktop", "codex", "codexDesktop"] as const;
  const isThere = (id: string) =>
    ["claude", "claudeDesktop", "codex"].includes(id) || added.has(id);
  let isHidden = false;
  const tools = (): ToolsState => ({
    agents: known.filter(isThere),
    tools: isHidden
      ? null
      : [...known, "tmux" as const].map((id) => ({
          id,
          isFound: isThere(id),
          about: id === "claude" ? "Version 2.1.358" : null,
          note: null,
          command: null,
          canInstall: !isThere(id),
        })),
    isLooking: false,
    installs,
  });

  /** As if installing it went on, from this window or another one. */
  function install(
    id: string,
    installing: ToolsState["installs"][string]["installing"],
    problem: string | null = null,
  ) {
    if (installing === null && problem === null) added.add(id);
    installs = { ...installs, [id]: { installing, problem } };
    sendTools(tools());
  }

  function answer(command: string, args: unknown): unknown {
    calls.push([command, args]);
    const refusal = refusals.get(command);
    if (refusal !== undefined) return Promise.reject(refusal);
    switch (command) {
      case "watch_settings":
        send = sender(args);
        send(state);
        return null;
      case "watch_tools":
        sendTools = sender(args);
        sendTools(tools());
        return null;
      case "look_for_tools":
        sendTools(tools());
        return null;
      case "install_tools":
        for (const id of (args as { tools: string[] }).tools) {
          const isGoing = installs[id]?.installing != null;
          if (!isThere(id) && !isGoing) install(id, null, failure);
        }
        return null;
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
      case "get_file_apps":
        return [
          { id: "a.one", name: "One" },
          { id: "b.two", name: "Two" },
        ];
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
    install,
    /** The agents are known, but not more about each tool. */
    hideTools: () => {
      isHidden = true;
    },
    failInstalls: (why: string | null) => {
      failure = why;
    },
    refuse: (command: string, why: string | null) => {
      if (why === null) refusals.delete(command);
      else refusals.set(command, why);
    },
    of: (command: string) =>
      calls.filter(([name]) => name === command).map(([, args]) => args),
  };
}
