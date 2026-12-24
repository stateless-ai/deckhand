// Fails when a pinned package was published only a few days ago. Many people
// and companies hold new versions back for a while, because a stolen account
// is mostly noticed within days. Then ./setup.sh would not work for them.

import { readFileSync } from "node:fs";

const DAYS = Number(process.argv[2] ?? 7);

/** Newer ones that are needed anyway, such as a security fix: name@version. */
const ALLOWED = new Set([]);

const read = (file) => readFileSync(file, "utf8");

// The file has two parts: one for pnpm itself, and one for the packages.
function npmPackages() {
  const parts = read("pnpm-lock.yaml").split("\npackages:\n").slice(1);
  if (parts.length !== 2) throw new Error("pnpm-lock.yaml has another form");
  return parts.flatMap((part) => {
    const [packages] = part.split("\nsnapshots:\n");
    const names = /^ {2}'?(@?[^@'\n]+)@([^'\n:(]+)'?:$/gm;
    return [...packages.matchAll(names)].map(([, name, version]) => ({
      name,
      version,
      find: npmDate,
    }));
  });
}

function rustPackages() {
  const found = read("Cargo.lock").matchAll(
    /^name = "(.+)"\nversion = "(.+)"\nsource = /gm,
  );
  return [...found].map(([, name, version]) => ({
    name,
    version,
    find: rustDate,
  }));
}

async function get(url) {
  for (let attempt = 1; ; attempt++) {
    const answer = await fetch(url, { signal: AbortSignal.timeout(20_000) })
      .then(async (response) => {
        if (!response.ok) throw new Error(`${url} answered ${response.status}`);
        return response.text();
      })
      .catch((error) => {
        if (attempt === 3) throw error;
      });
    if (answer !== undefined) return answer;
  }
}

async function npmDate({ name, version }) {
  const url = `https://registry.npmjs.org/${name.replace("/", "%2f")}`;
  return JSON.parse(await get(url)).time[version];
}

async function rustDate({ name, version }) {
  const short = { 1: "1", 2: "2", 3: `3/${name[0]}` }[name.length];
  const folder = short ?? `${name.slice(0, 2)}/${name.slice(2, 4)}`;
  const lines = await get(
    `https://index.crates.io/${folder}/${name}`.toLowerCase(),
  );
  const entries = lines
    .trim()
    .split("\n")
    .map((line) => JSON.parse(line));
  return entries.find((entry) => entry.vers === version)?.pubtime;
}

const waiting = [...npmPackages(), ...rustPackages()];
const count = waiting.length;
if (count < 100) throw new Error(`Only ${count} packages were found`);
const young = [];
async function work() {
  for (let next = waiting.pop(); next; next = waiting.pop()) {
    const date = Date.parse(await next.find(next));
    const id = `${next.name}@${next.version}`;
    if (Number.isNaN(date)) throw new Error(`No date was found for ${id}`);
    const days = Math.floor((Date.now() - date) / 86_400_000);
    if (days < DAYS && !ALLOWED.has(id)) young.push({ id, days });
  }
}
await Promise.all(Array.from({ length: 24 }, work));

if (young.length > 0) {
  young.sort((a, b) => a.days - b.days);
  console.log(`Younger than ${DAYS} days:`);
  for (const { id, days } of young) console.log(`  ${id}, ${days} days`);
  process.exit(1);
}
console.log(`All ${count} packages are at least ${DAYS} days old.`);
