export type Span =
  | { kind: "text" | "bold" | "code"; text: string }
  | { kind: "link"; text: string; url: string };

export type Item = { depth: number; marker: string; spans: Span[] };

export type Block =
  | { kind: "paragraph" | "heading" | "quote"; spans: Span[] }
  | { kind: "list"; items: Item[] }
  | { kind: "code"; text: string }
  | { kind: "table"; rows: Span[][][] }
  | { kind: "rule" };

const SPAN =
  /`(?<code>[^`]+)`|\*\*(?<bold>(?![\s*])(?:(?!\*\*)[\s\S])*(?<!\s))\*\*|\[(?<words>[^[\]]+)\]\((?<url>https?:\/\/[^\s)]+)\)|(?<bare>https?:\/\/[^\s<>"`)]+)/g;

const plain = (text: string) => text.replaceAll("`", "");

/** Splits a text into words, code, bold and links. All others stay text. */
export function splitLine(text: string): Span[] {
  const spans: Span[] = [];
  let done = 0;
  const say = (end: number) => {
    if (end > done) spans.push({ kind: "text", text: text.slice(done, end) });
  };
  for (const match of text.matchAll(SPAN)) {
    const { code, bold, words, url, bare } = match.groups ?? {};
    say(match.index);
    done = match.index + match[0].length;
    if (code !== undefined) spans.push({ kind: "code", text: code });
    else if (bold !== undefined)
      spans.push({ kind: "bold", text: plain(bold) });
    else if (words !== undefined && url !== undefined)
      spans.push({ kind: "link", text: plain(words), url });
    else if (bare !== undefined) {
      // The end of a sentence is not part of the link.
      const link = bare.replace(/[.,;:!?*]+$/, "");
      done -= bare.length - link.length;
      spans.push({ kind: "link", text: link, url: link });
    }
  }
  say(text.length);
  return spans;
}

const FENCE = /^(?<indent>\s*)(?<ticks>`{3,})[^`]*$/;
const RULE = /^\s*(?:-{3,}|\*{3,}|_{3,})\s*$/;
const HEADING = /^#{1,6}\s+(?<words>.*\S)/;
const ITEM = /^(?<indent>\s*)(?<marker>[-*+]|\d{1,3}[.)])\s+(?<words>.*\S)/;
const QUOTE = /^\s*> ?/;
const ROW = /^\s*\|/;
const UNDER_HEAD = /^\s*\|[\s|:-]*-[\s|:-]*$/;

const isTable = (line: string, next: string | undefined) =>
  ROW.test(line) && next !== undefined && UNDER_HEAD.test(next);

const startsBlock = (line: string, next: string | undefined) =>
  [FENCE, RULE, HEADING, ITEM, QUOTE].some((form) => form.test(line)) ||
  isTable(line, next);

const cells = (line: string) =>
  line
    .trim()
    .replace(/^\|/, "")
    .replace(/(?<!\\)\|$/, "")
    .split(/(?<!\\)\|/)
    .map((cell) => splitLine(cell.replaceAll("\\|", "|").trim()));

/** Splits a reply in Markdown into blocks. Whatever is unusual stays text, and
 * no word is ever left out. */
export function splitReply(text: string): Block[] {
  const lines = text.split(/\r?\n/);
  const blocks: Block[] = [];
  let at = 0;

  /** Takes lines for as long as they belong together. */
  const takeWhile = (
    belongs: (line: string, next: string | undefined) => boolean,
  ) => {
    const from = at;
    for (; at < lines.length; at++) {
      if (!belongs(lines[at] ?? "", lines[at + 1])) break;
    }
    return lines.slice(from, at);
  };

  while (at < lines.length) {
    const line = lines[at] ?? "";
    const fence = FENCE.exec(line)?.groups;
    const heading = HEADING.exec(line)?.groups;
    if (line.trim() === "") {
      at++;
    } else if (fence) {
      const { indent = "", ticks = "" } = fence;
      const isEnd = new RegExp(`^\\s*\`{${ticks.length},}\\s*$`);
      const before = new RegExp(`^\\s{0,${indent.length}}`);
      at++;
      const inside = takeWhile((one) => !isEnd.test(one));
      at++;
      const code = inside.map((one) => one.replace(before, "")).join("\n");
      blocks.push({ kind: "code", text: code });
    } else if (RULE.test(line)) {
      at++;
      blocks.push({ kind: "rule" });
    } else if (heading) {
      at++;
      blocks.push({ kind: "heading", spans: splitLine(heading.words ?? "") });
    } else if (isTable(line, lines[at + 1])) {
      const [head = "", , ...rows] = takeWhile((one) => ROW.test(one));
      blocks.push({ kind: "table", rows: [head, ...rows].map(cells) });
    } else if (ITEM.test(line)) {
      blocks.push(takeList());
    } else if (QUOTE.test(line)) {
      const quote = takeWhile((one) => QUOTE.test(one));
      const words = quote.map((one) => one.replace(QUOTE, "")).join("\n");
      blocks.push({ kind: "quote", spans: splitLine(words) });
    } else {
      const from = at++;
      takeWhile((one, next) => one.trim() !== "" && !startsBlock(one, next));
      const words = lines.slice(from, at).join("\n");
      blocks.push({ kind: "paragraph", spans: splitLine(words) });
    }
  }
  return blocks;

  function takeList(): Block {
    const items: Item[] = [];
    while (at < lines.length) {
      const line = lines[at] ?? "";
      const item = RULE.test(line) ? undefined : ITEM.exec(line)?.groups;
      if (!item) {
        // Empty lines between items are fine, but not at the end of the list.
        const next = lines.slice(at).findIndex((one) => one.trim() !== "");
        const after = lines[at + next] ?? "";
        if (next < 1 || RULE.test(after) || !ITEM.test(after)) break;
        at += next;
        continue;
      }
      const { indent = "", marker = "", words = "" } = item;
      at++;
      const more = takeWhile(
        (one, next) => /^\s+\S/.test(one) && !startsBlock(one, next),
      );
      items.push({
        depth: Math.min(5, Math.floor(indent.length / 2)),
        marker: /^\d/.test(marker) ? marker : "•",
        spans: splitLine([words, ...more.map((one) => one.trim())].join(" ")),
      });
    }
    return { kind: "list", items };
  }
}
