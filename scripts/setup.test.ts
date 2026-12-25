// @vitest-environment node
//
// Runs setup.sh with stand-ins for every tool, in folders of its own. Nothing
// is really installed, built, closed or opened.
// biome-ignore-all lint/suspicious/noTemplateCurlyInString: it is for the shell

import { spawn, spawnSync } from "node:child_process";
import {
  chmodSync,
  copyFileSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";

const plist = (id: string) =>
  `<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict><key>CFBundleIdentifier</key><string>${id}</string></dict></plist>`;

const OURS = "app.deckhand.desktop";

/** What each stand-in does besides writing down that it was called. */
const tools: Record<string, string> = {
  node: 'exit "${NODE_IS_OLD:-0}"',
  pnpm: `case "$1" in
    --version) echo "\${PNPM_VERSION:-12.30.1}" ;;
    install) exit "\${PACKAGES_BLOCKED:-0}" ;;
    tauri)
      [ -z "\${BUILD_FAILS:-}" ] || exit 1
      app=target/release/bundle/macos/Deckhand.app/Contents
      mkdir -p "$app/MacOS"
      printf '%s' '${plist(OURS)}' > "$app/Info.plist"
      printf '#!/bin/bash\\necho "app $*" >> "$CALLS"\\n' > "$app/MacOS/deckhand"
      chmod +x "$app/MacOS/deckhand" ;;
  esac`,
  rustup:
    'case "$1 $2" in "toolchain list") echo "${TOOLCHAINS-stable-aarch64-apple-darwin (default)}" ;; esac',
  cargo: "",
  rustc: 'echo "rustc 1.${RUST_MINOR:-100}.1 (abc 2026-11-25)"',
  tmux: "",
  gh: "",
  claude: "",
  codex: "",
  brew: `case "$1" in
    --prefix) echo "$PLACE/prefix\${2:+/opt/$2}" ;;
    install)
      [ "\${BREW_FAILS:-}" != "\${*: -1}" ] || exit 1
      for name in "$@"; do :; done
      case "$name" in
        rustup)
          mkdir -p "$PLACE/prefix/opt/rustup/bin"
          cp "$PLACE/spare/rustup" "$PLACE/spare/rustc" "$PLACE/spare/cargo" "$PLACE/prefix/opt/rustup/bin" ;;
        claude-code) cp "$PLACE/spare/claude" "$PLACE/bin" ;;
        node)
          mkdir -p "$PLACE/prefix/opt/node/bin"
          printf '#!/bin/bash\\nexit 0\\n' > "$PLACE/prefix/opt/node/bin/node"
          chmod +x "$PLACE/prefix/opt/node/bin/node" ;;
        *) cp "$PLACE/spare/$name" "$PLACE/bin" ;;
      esac ;;
  esac`,
};

/** Part of every Mac, but not to be called for real. */
const system: Record<string, string> = {
  uname: 'echo "${SYSTEM:-Darwin}"',
  sw_vers: 'echo "${MACOS:-27.0}"',
  sysctl: 'echo "${APPLE_SILICON-1}"',
  "xcode-select": 'if [ "$1" = -p ]; then exit "${NO_APPLE_TOOLS:-0}"; fi',
  curl: "exit 1",
  open: "",
  pgrep:
    'for id in $(cat "$PLACE/open-copies" 2>/dev/null); do ps -p "$id" -o stat= | grep -qv Z && echo "$id"; done',
};

const made: string[] = [];

afterEach(() => {
  for (const folder of made.splice(0)) rmSync(folder, { recursive: true });
});

function mac(missing: string[] = []) {
  const place = mkdtempSync(join(tmpdir(), "deckhand setup "));
  made.push(place);
  const at = (...parts: string[]) => join(place, ...parts);
  for (const folder of ["bin", "spare", "repo", "home", "Applications"]) {
    mkdirSync(at(folder));
  }
  const write = (path: string, name: string, body: string) => {
    writeFileSync(
      path,
      `#!/bin/bash\necho "${name} $*" >> "$CALLS"\n${body}\n`,
    );
    chmodSync(path, 0o755);
  };
  for (const [name, body] of Object.entries(tools)) {
    write(at("spare", name), name, body);
    if (!missing.includes(name)) write(at("bin", name), name, body);
  }
  for (const [name, body] of Object.entries(system)) {
    write(at("bin", name), name, body);
  }
  copyFileSync("setup.sh", at("repo", "setup.sh"));
  writeFileSync(at("calls"), "");

  return {
    at,
    run(args: string[] = [], env: Record<string, string> = {}, input = "") {
      writeFileSync(at("calls"), "");
      const result = spawnSync("/bin/bash", [at("repo", "setup.sh"), ...args], {
        input,
        encoding: "utf8",
        env: {
          PATH: `${at("bin")}:/usr/bin:/bin:/usr/sbin:/sbin`,
          HOME: at("home"),
          SHELL: "/bin/zsh",
          PLACE: place,
          CALLS: at("calls"),
          DECKHAND_BREW_PLACES: "/no/such/place",
          DECKHAND_APPLICATIONS: at("Applications"),
          ...env,
        },
      });
      const calls = readFileSync(at("calls"), "utf8").trim().split("\n");
      return {
        code: result.status,
        text: result.stdout + result.stderr,
        calls,
        installs: calls.filter((call) => call.startsWith("brew install")),
      };
    },
  };
}

describe("setup.sh", () => {
  it("installs nothing when everything is there", () => {
    const { run, at } = mac();
    const first = run();
    expect(first.text).toContain("Done. Deckhand is in");
    expect(first.code).toBe(0);
    expect(first.installs).toEqual([]);
    const app = at("Applications", "Deckhand.app");
    expect(first.calls).toContain(`open ${app}`);
    expect(existsSync(join(app, "Contents/MacOS/deckhand"))).toBe(true);
    expect(run().code).toBe(0);
  });

  it("installs what the build needs, and only names the rest", () => {
    const missing = Object.keys(tools).filter((name) => name !== "brew");
    const { run } = mac(missing);
    const result = run();
    expect(result.text).toContain("Done.");
    expect(result.installs).toEqual([
      "brew install node",
      "brew install pnpm",
      "brew install rustup",
    ]);
    for (const what of ["--cask claude-code", "--cask codex", "tmux", "gh"]) {
      expect(result.text).toContain(`To add it: brew install ${what}\n`);
    }
  });

  it.each([
    ["y\ny\ny\ny\n", ["--cask claude-code", "--cask codex", "tmux", "gh"]],
    ["n\nyes\n\ny\n", ["--cask codex", "gh"]],
    ["\n\n\n\n", []],
    ["", []],
  ])("asks about each tool for agents, answers %j", (answers, wanted) => {
    const env = { DECKHAND_ANSWERS: "1" };
    const missing = ["claude", "codex", "tmux", "gh"];
    const result = mac(missing).run([], env, answers);
    expect(result.code).toBe(0);
    expect(result.installs).toEqual(
      wanted.map((what) => `brew install ${what}`),
    );
  });

  it("puts newer tools beside those that are too old", () => {
    const env = { NODE_IS_OLD: "1", PNPM_VERSION: "9.15.0" };
    const { run } = mac();
    const result = run([], env);
    expect(result.installs).toEqual(["brew install node", "brew install pnpm"]);
    // The stand-in stays old, as pnpm does when Homebrew cannot help.
    expect(result.code).toBe(1);
    expect(result.text).toContain("pnpm is too old");
  });

  it("does not update Rust by itself", () => {
    const result = mac().run([], { RUST_MINOR: "80" });
    expect(result.code).toBe(1);
    expect(result.text).toContain("rustup update stable");
    expect(result.calls.join("\n")).not.toContain("rustup update");
  });

  it("finds the compiler that Homebrew keeps off the PATH", () => {
    const { run, at } = mac(["rustc", "cargo"]);
    const hidden = at("prefix/opt/rustup/bin");
    mkdirSync(hidden, { recursive: true });
    for (const name of ["rustup", "rustc", "cargo"]) {
      copyFileSync(at("spare", name), join(hidden, name));
    }
    const result = run();
    expect(result.code).toBe(0);
    expect(result.installs).toEqual([]);
    expect(result.calls.join("\n")).not.toContain("rustup toolchain install");
  });

  it("installs a compiler only when there is none", () => {
    const { run } = mac();
    const command = "rustup toolchain install stable --profile minimal";
    expect(run().calls).not.toContain(command);
    expect(run([], { TOOLCHAINS: "" }).calls).toContain(command);
  });

  it("finds a Claude Code that is not on the PATH", () => {
    const { run, at } = mac(["claude"]);
    mkdirSync(at("home", ".local/bin"), { recursive: true });
    symlinkSync(at("spare", "claude"), at("home", ".local/bin/claude"));
    expect(run().installs).toEqual([]);
  });

  it.each([
    [{ BREW_FAILS: "node" }, ["node"], "Node could not be installed"],
    [{ NO_APPLE_TOOLS: "2" }, [], "Command Line Tools are missing"],
    [{ MACOS: "13.7" }, [], "needs macOS 14"],
    [{ SYSTEM: "Linux" }, [], "is a Mac app"],
    [{ APPLE_SILICON: "" }, [], "needs a Mac with Apple silicon"],
    [{ BUILD_FAILS: "1" }, [], "could not be built"],
    [{ PACKAGES_BLOCKED: "1" }, [], "use the DMG"],
    [{}, ["brew"], "Homebrew could not be downloaded"],
  ])("stops at the first problem: %j", (env, missing, reason) => {
    const { run, at } = mac(missing);
    const result = run([], env as Record<string, string>);
    expect(result.code).toBe(1);
    expect(result.text).toContain(reason);
    expect(result.text).not.toContain("Done");
    expect(existsSync(at("Applications", "Deckhand.app"))).toBe(false);
  });

  it("only builds with --no-install", () => {
    const { run, at } = mac(["tmux", "gh", "claude", "codex", "brew"]);
    const result = run(["--no-install"]);
    expect(result.code).toBe(0);
    expect(result.calls.join("\n")).not.toMatch(/brew|open|curl/);
    expect(existsSync(at("Applications", "Deckhand.app"))).toBe(false);

    const without = mac(["node"]).run(["--no-install"]);
    expect(without.code).toBe(1);
    expect(without.text).toContain("Node is missing");
    expect(without.installs).toEqual([]);
  });

  it("leaves another app of the same name alone", () => {
    const { run, at } = mac();
    const other = at("Applications", "Deckhand.app", "Contents");
    mkdirSync(other, { recursive: true });
    writeFileSync(join(other, "Info.plist"), plist("com.example.other"));
    const result = run();
    expect(result.code).toBe(1);
    expect(result.text).toContain("another app called Deckhand");
    expect(readFileSync(join(other, "Info.plist"), "utf8")).toContain(
      "example.other",
    );
  });

  it("closes an open copy before it is replaced", async () => {
    const { run, at } = mac();
    const open = spawn("/bin/sleep", ["30"]);
    const closed = new Promise((resolve) => open.on("exit", resolve));
    writeFileSync(at("open-copies"), `${open.pid}`);
    const result = run();
    expect(result.text).toContain("Closing the open Deckhand");
    expect(result.code).toBe(0);
    await closed;
    expect(open.signalCode).toBe("SIGTERM");
  });

  it("lets the app take itself out", () => {
    const { run } = mac();
    expect(run(["--uninstall"]).text).toContain("not installed");
    run();
    const result = run(["--uninstall", "--yes"]);
    expect(result.code).toBe(0);
    expect(result.calls).toEqual(["app --uninstall --yes"]);
  });

  it("does not know other options", () => {
    const result = mac().run(["--remove"]);
    expect(result.code).toBe(1);
    expect(result.text).toContain("Unknown option");
  });
});
