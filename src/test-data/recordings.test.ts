import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { expect, it } from "vitest";
import { privateDetails } from "./private-details";

const folder = "fixtures/claude";
const files = readdirSync(folder);

it("finds the recordings", () => {
  expect(files.length).toBeGreaterThan(10);
});

// The repo is public. Recordings come from real sessions.
it.each(files)("%s holds nothing private", (file) => {
  const text = readFileSync(join(folder, file), "utf8");
  expect(privateDetails(text)).toEqual([]);
});
