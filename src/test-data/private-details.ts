/**
 * Finds things that must not be in a public test file.
 * Returns each one found, in order of position in the text, without repeats.
 */

type Hit = { index: number; value: string };

/** /Users/ or /home/ plus a name of letters, digits, _ . - (exactly "demo" is allowed). */
const HOME = /(?:\/Users\/|\/home\/)[A-Za-z0-9._-]+/g;
/** An email address (@example.com ones are allowed). */
const EMAIL = /[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}/g;
/** A UUID: 8-4-4-4-12 hex digits, upper or lower case. */
const UUID =
  /\b[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}\b/g;
/** A tool call id: toolu_ and at least 8 letters or digits. */
const TOOL_CALL_ID = /toolu_[A-Za-z0-9]{8,}/g;
/** A key: sk- and at least 16 letters, digits, _ or -. */
const SECRET_KEY = /sk-[A-Za-z0-9_-]{16,}/g;
/** A temporary folder: /private/tmp/ or /var/folders/ (returned as-is). */
const TEMP_FOLDER = /\/private\/tmp\/|\/var\/folders\//g;

function findAll(
  text: string,
  pattern: RegExp,
  keep: (value: string) => boolean,
): Hit[] {
  return [...text.matchAll(pattern)]
    .map((match) => ({ index: match.index, value: match[0] }))
    .filter((hit) => keep(hit.value));
}

export function privateDetails(text: string): string[] {
  const hits: Hit[] = [
    ...findAll(
      text,
      HOME,
      (value) => value.slice(value.lastIndexOf("/") + 1) !== "demo",
    ),
    ...findAll(
      text,
      EMAIL,
      (value) => value.endsWith("@example.com") === false,
    ),
    ...findAll(text, UUID, () => true),
    ...findAll(text, TOOL_CALL_ID, () => true),
    ...findAll(text, SECRET_KEY, () => true),
    ...findAll(text, TEMP_FOLDER, () => true),
  ];
  hits.sort((a, b) => a.index - b.index);
  const seen = new Set<string>();
  const out: string[] = [];
  for (const hit of hits) {
    if (seen.has(hit.value) === false) {
      seen.add(hit.value);
      out.push(hit.value);
    }
  }
  return out;
}
