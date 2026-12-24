import { describe, expect, it } from "vitest";
import { type Block, type Span, splitLine, splitReply } from "./reply";

/** Short to read: bold in *, code in ` and links as <words url>. */
const short = (spans: Span[]) =>
  spans
    .map((span) => {
      if (span.kind === "bold") return `{b ${span.text}}`;
      if (span.kind === "code") return `{c ${span.text}}`;
      if (span.kind === "link") return `{l ${span.text} ${span.url}}`;
      return span.text;
    })
    .join("");

const told = (blocks: Block[]) =>
  blocks.map((block) => {
    switch (block.kind) {
      case "list":
        return block.items.map(
          (item) => `${item.depth} ${item.marker} ${short(item.spans)}`,
        );
      case "table":
        return block.rows.map((row) => row.map(short));
      case "code":
        return `code ${block.text}`;
      case "rule":
        return "rule";
      default:
        return `${block.kind} ${short(block.spans)}`;
    }
  });

describe("splitLine", () => {
  it.each([
    ["", ""],
    ["Run `pnpm test` now", "Run {c pnpm test} now"],
    ["**Bold `x`** end", "{b Bold x} end"],
    ["**a** and **b**", "{b a} and {b b}"],
    ["2 ** 3 ** 4", "2 ** 3 ** 4"],
    ["`**no**`", "{c **no**}"],
    ["See [the docs](https://a.b/c).", "See {l the docs https://a.b/c}."],
    ["[x](javascript:alert(1))", "[x](javascript:alert(1))"],
    ["[x](file:///etc/hosts)", "[x](file:///etc/hosts)"],
    [
      "At https://a.b/c?d=1, then",
      "At {l https://a.b/c?d=1 https://a.b/c?d=1}, then",
    ],
    ["(http://a.b)", "({l http://a.b http://a.b})"],
    ["<b>hi</b> a_b_c *d*", "<b>hi</b> a_b_c *d*"],
  ])("%s", (text, expected) => {
    expect(short(splitLine(text))).toBe(expected);
    expect(splitLine(text).every((span) => span.text !== "")).toBe(true);
  });

  it("stays fast with text that nearly fits", () => {
    const start = performance.now();
    for (const part of ["**a", "[", "`", "** ", "[a](https://"]) {
      splitLine(part.repeat(20_000));
    }
    expect(performance.now() - start).toBeLessThan(2000);
  });
});

describe("splitReply", () => {
  it.each<[string, string, unknown[]]>([
    ["nothing", "", []],
    [
      "paragraphs",
      "One\ntwo\r\n\nThree",
      ["paragraph One\ntwo", "paragraph Three"],
    ],
    ["a heading", "## Title\nText", ["heading Title", "paragraph Text"]],
    ["no heading", "#1 is `x`", ["paragraph #1 is {c x}"]],
    [
      "code",
      "Look:\n```ts\n# no heading\n\n- no item\n```\nDone",
      ["paragraph Look:", "code # no heading\n\n- no item", "paragraph Done"],
    ],
    ["code without an end", "```\na\n  b", ["code a\n  b"]],
    ["code in code", "````\n```\na\n```\n````", ["code ```\na\n```"]],
    ["indented code", "  ```\n  a\n    b\n  ```", ["code a\n  b"]],
    [
      "a list",
      "- one\n  more\n  - two\n\n3. three\n\nEnd",
      [["0 • one more", "1 • two", "0 3. three"], "paragraph End"],
    ],
    [
      "code inside a list",
      "- one\n  ```\n  x\n  ```\n- two",
      [["0 • one"], "code x", ["0 • two"]],
    ],
    [
      "a list right after words",
      "Did:\n- **a**",
      ["paragraph Did:", ["0 • {b a}"]],
    ],
    [
      "a table",
      "| A | B |\n|---|:-:|\n| `x\\|y` | |\nEnd",
      [
        [
          ["A", "B"],
          ["{c x|y}", ""],
        ],
        "paragraph End",
      ],
    ],
    ["no table", "a | b\nc", ["paragraph a | b\nc"]],
    ["a line like a table", "| a |\nb", ["paragraph | a |\nb"]],
    ["a quote", "> one\n> two", ["quote one\ntwo"]],
    ["rules", "---\n* * *\n***", ["rule", ["0 • * *"], "rule"]],
    ["a list, then a rule", "- a\n\n---", [["0 • a"], "rule"]],
  ])("%s", (_, text, expected) => {
    expect(told(splitReply(text))).toEqual(expected);
  });

  it("leaves out no word, whatever the reply looks like", () => {
    const parts = ["- ", "1. ", "> ", "# ", "```", "| ", "|-|", "---", "  "];
    for (const first of parts) {
      for (const second of parts) {
        const text = `${first}w1\n${second}w2\n\n${first}${second}w3\nw4`;
        const found = JSON.stringify(splitReply(text));
        // The language of a block of code is the only thing that may go.
        for (const word of ["w1", "w2", "w3", "w4"]) {
          const isLanguage = new RegExp(`\`\`\`${word}`).test(text);
          const isUnderHead = first === "| " && second === "|-|";
          if (!isLanguage && !isUnderHead) {
            expect(found, JSON.stringify(text)).toContain(word);
          }
        }
      }
    }
  });
});
