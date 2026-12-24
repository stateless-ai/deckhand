// Runs every check: `pnpm check`. On GitHub `--part=any` runs what works on
// every system, and `--part=mac` the rest, because Macs are scarce there.
// What does not depend on each other runs at
// the same time. Prints the output of a check only when it fails.

import { spawn } from "node:child_process";
import { existsSync, mkdirSync, writeFileSync } from "node:fs";
import { delimiter } from "node:path";
import { styleText } from "node:util";

// Homebrew's rustup is not on the PATH by default.
const rustup = "/opt/homebrew/opt/rustup/bin";
const path = [process.env.PATH, ...(existsSync(rustup) ? [rustup] : [])];
const env = { ...process.env, PATH: path.join(delimiter) };

const anywhere = [
  [
    ["Lint", "pnpm", ["lint"]],
    ["Types", "pnpm", ["typecheck"]],
    ["Window tests", "pnpm", ["test", "src"]],
    ["Rust format", "cargo", ["fmt", "--all", "--check"]],
    ["Problems in npm packages", "pnpm", ["audit"]],
    ["Problems in Rust packages", "cargo", ["audit"]],
    ["Secrets and personal paths", "bash", ["scripts/scan.sh"]],
  ],
];

const mac = [
  [["Setup script", "pnpm", ["test", "scripts"]]],
  // Tauri embeds the built page, so it has to exist before Rust builds.
  [["Page", "pnpm", ["build"]]],
  [
    [
      "Rust lint",
      "cargo",
      "clippy --workspace --all-targets --locked -- -D warnings".split(" "),
      // A folder of its own, or it would wait for the tests.
      { CARGO_TARGET_DIR: "target/clippy" },
    ],
    ["Rust tests", "cargo", ["test", "--workspace", "--locked"]],
  ],
  [["The app opens and shows its cards", "bash", ["scripts/self-test.sh"]]],
];

// The reason is at the end, after hundreds of lines about what went well.
function end(output) {
  const lines = output
    .split("\n")
    .filter(
      (line) => !/^\s+(Compiling|Checking|Downloaded) |^test .* ok$/.test(line),
    );
  return lines.slice(-120).join("\n");
}

function run([name, program, args, more = {}]) {
  const began = Date.now();
  return new Promise((resolve) => {
    const child = spawn(program, args, { env: { ...env, ...more } });
    const parts = [];
    child.stdout.on("data", (part) => parts.push(part));
    child.stderr.on("data", (part) => parts.push(part));
    child.on("error", (error) => parts.push(Buffer.from(`${error.message}\n`)));
    child.on("close", (code) => {
      const seconds = ((Date.now() - began) / 1000).toFixed(0);
      const isGood = code === 0;
      const sign = isGood
        ? styleText("green", "ok")
        : styleText("red", "FAILED");
      console.log(`${sign}  ${name} (${seconds} s)`);
      if (!isGood) {
        const output = Buffer.concat(parts).toString();
        const file = `target/failed-${name.toLowerCase().replaceAll(" ", "-")}.log`;
        mkdirSync("target", { recursive: true });
        writeFileSync(file, output);
        console.log(`${end(output)}\nAll of it is in ${file}`);
      }
      resolve(isGood);
    });
  });
}

const part = process.argv.find((arg) => arg.startsWith("--part="))?.slice(7);
const parts = { any: anywhere, mac };
if (part !== undefined && !(part in parts)) {
  console.log("Unknown part: use --part=any or --part=mac");
  process.exit(1);
}
// Together, the first groups of both run at the same time.
const groups = part
  ? parts[part]
  : [[...anywhere.flat(), ...mac[0]], ...mac.slice(1)];

for (const group of groups) {
  const results = await Promise.all(group.map(run));
  if (results.includes(false)) {
    console.log("\nNot all checks passed.");
    process.exit(1);
  }
}
console.log("\nAll checks passed.");
