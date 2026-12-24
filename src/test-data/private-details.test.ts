import { expect, it } from "vitest";
import { privateDetails } from "./private-details";

// Secret-looking strings are built from parts so this file holds no complete ones.
const samHome = ["/Users", "sam"].join("/");
const aliceHome = ["/home", "alice"].join("/");
const email = ["sam@corp", ".com"].join("");
const uuid = ["550e8400-e29b-41d4-a716", "-446655440000"].join("");
const toolCallId = ["toolu_", "abcd1234"].join("");
const key = ["sk", "a".repeat(20)].join("-");
const tempPosix = ["/private", "tmp", ""].join("/");
const tempMac = ["/var", "folders", ""].join("/");

const rows: [string, string[]][] = [
  // Each kind alone.
  [samHome, [samHome]],
  [aliceHome, [aliceHome]],
  [email, [email]],
  [uuid, [uuid]],
  [toolCallId, [toolCallId]],
  [key, [key]],
  [tempPosix, [tempPosix]],
  [tempMac, [tempMac]],
  // The "demo" home folder is fine.
  ["/Users/demo/project", []],
  // A name that merely starts with "demo" is not.
  ["/Users/demo2/x", ["/Users/demo2"]],
  // example.com mail is fine.
  ["a@example.com", []],
  // Nothing private at all.
  ["session-1 call-2", []],
  // The same home folder twice is reported once.
  [`${samHome} and ${samHome}`, [samHome]],
  // An email followed by a home folder gives both, in that order.
  [`${email} ${samHome}`, [email, samHome]],
  // Empty input.
  ["", []],
];

it.each(rows)("privateDetails on %s", (text, expected) => {
  expect(privateDetails(text)).toEqual(expected);
});
