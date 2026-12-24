// Shows which lines the tests reach, of Rust and the windows in one report:
// `pnpm coverage`. It is only to look at, and no part of `pnpm check`.

import { spawn } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { delimiter, relative, resolve } from "node:path";

// Homebrew's rustup is not on the PATH by default.
const rustup = "/opt/homebrew/opt/rustup/bin";
const path = [process.env.PATH, ...(existsSync(rustup) ? [rustup] : [])];
const env = { ...process.env, PATH: path.join(delimiter) };

const folder = "target/coverage";
const report = `${folder}/index.html`;

function run(program, line) {
  return new Promise((done) => {
    const child = spawn(program, line.split(" "), { env });
    const parts = [];
    child.stdout.on("data", (part) => parts.push(part));
    child.stderr.on("data", (part) => parts.push(part));
    child.on("error", (error) => parts.push(Buffer.from(error.message)));
    child.on("close", (code) => {
      if (code === 0) return done();
      console.log(Buffer.concat(parts).toString().slice(-8000));
      console.log(
        `\n${program} failed. The report needs: brew install cargo-llvm-cov lcov`,
      );
      process.exit(1);
    });
  });
}

/** Where the tests inside a Rust file begin. They are not code to be tested. */
function testsBegin(file) {
  const lines = readFileSync(file, "utf8").split("\n");
  const index = lines.findIndex(
    (line, at) =>
      line === "#[cfg(test)]" && /^mod \w+ \{/.test(lines[at + 1] ?? ""),
  );
  return index === -1 ? Number.POSITIVE_INFINITY : index + 1;
}

/** Only the lines and how often each ran, with paths from this folder. */
function linesOf(file) {
  const kept = [];
  let end = 0;
  for (const line of readFileSync(file, "utf8").split("\n")) {
    if (line.startsWith("SF:")) {
      const source = resolve(line.slice(3));
      end = testsBegin(source);
      kept.push(`SF:${relative(".", source)}`);
    } else if (line.startsWith("DA:")) {
      if (Number.parseInt(line.slice(3), 10) < end) kept.push(line);
    } else if (line === "end_of_record") {
      kept.push(line);
    }
  }
  return `${kept.join("\n")}\n`;
}

mkdirSync(folder, { recursive: true });
// Tauri embeds the built page, so it has to exist before Rust builds.
await Promise.all([
  run("pnpm", "build"),
  run("rustup", "component add llvm-tools"),
]);
await Promise.all([
  run(
    "cargo",
    `llvm-cov --workspace --locked --lcov --output-path ${folder}/rust.info --ignore-filename-regex (^|/)(tests|recordings|decisions)\\.rs$`,
  ),
  run(
    "pnpm",
    `exec vitest run src --coverage.enabled --coverage.reporter=lcovonly --coverage.reportsDirectory=${folder}/windows --coverage.include=src/**/*.{ts,tsx} --coverage.exclude=src/test-data/** --coverage.exclude=src/test-setup.ts --coverage.exclude=**/*.test.*`,
  ),
]);
writeFileSync(
  `${folder}/all.info`,
  linesOf(`${folder}/rust.info`) + linesOf(`${folder}/windows/lcov.info`),
);
await run(
  "genhtml",
  `${folder}/all.info --output-directory ${folder} --title Deckhand --hierarchical`,
);
console.log(`The report is in ${report}`);
if (!process.argv.includes("--quiet")) await run("open", report);
