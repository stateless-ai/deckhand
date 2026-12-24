import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { expect, it } from "vitest";
import { privateDetails } from "./private-details";

const files = ["claude", "codex"].flatMap((tool) =>
  readdirSync(join("fixtures", tool)).map((name) =>
    join("fixtures", tool, name),
  ),
);

it("finds the recordings", () => {
  expect(files.length).toBeGreaterThan(25);
});

// The repo is public. Recordings come from real sessions.
it.each(files)("%s holds nothing private", (file) => {
  const text = readFileSync(file, "utf8");
  expect(privateDetails(text)).toEqual([]);
});
