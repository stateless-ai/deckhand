import { expect, it } from "vitest";
import { sortSessions } from "./order";
import type { Session } from "./session";

/** Fills every field with a plain default, then applies overrides. */
function make(overrides: Partial<Session>): Session {
  return {
    id: "s1",
    tool: "claude",
    model: "test-model",
    title: "A title",
    path: "/tmp",
    branch: "main",
    status: "working",
    reason: null,
    needsYouSince: null,
    message: null,
    agent: null,
    place: null,
    subagents: [],
    pullRequest: null,
    issue: null,
    git: null,
    githubAsOf: null,
    startedAt: 0,
    updatedAt: 0,
    ...overrides,
  };
}

const ids = (sessions: Session[]): string[] => sessions.map((s) => s.id);

it("all seven statuses given in reverse come out in group order", () => {
  const sessions = [
    make({ id: "lost", status: "lost", startedAt: 7 }),
    make({ id: "quiet", status: "quiet", startedAt: 6 }),
    make({ id: "starting", status: "starting", startedAt: 5 }),
    make({ id: "finished", status: "finished", startedAt: 4 }),
    make({ id: "working", status: "working", startedAt: 3 }),
    make({ id: "error", status: "error", startedAt: 2 }),
    make({
      id: "needs_you",
      status: "needs_you",
      startedAt: 1,
      needsYouSince: 1,
    }),
  ];
  expect(ids(sortSessions(sessions, []))).toEqual([
    "needs_you",
    "error",
    "working",
    "finished",
    "starting",
    "quiet",
    "lost",
  ]);
});

it("needs_you: longest wait first, null needsYouSince last, equal times keep previousOrder", () => {
  const a = make({ id: "a", status: "needs_you", needsYouSince: 300 });
  const b = make({ id: "b", status: "needs_you", needsYouSince: 100 });
  const c = make({ id: "c", status: "needs_you", needsYouSince: null });
  const d = make({ id: "d", status: "needs_you", needsYouSince: 100 });
  expect(ids(sortSessions([a, c, b, d], ["a", "b", "c", "d"]))).toEqual([
    "b",
    "d",
    "a",
    "c",
  ]);
});

it("working sessions keep previousOrder even when startedAt says otherwise", () => {
  const a = make({ id: "a", startedAt: 100 });
  const b = make({ id: "b", startedAt: 50 });
  const c = make({ id: "c", startedAt: 10 });
  expect(ids(sortSessions([a, b, c], ["c", "a", "b"]))).toEqual([
    "c",
    "a",
    "b",
  ]);
});

it("starting, quiet and lost mix in previousOrder and are not split by status", () => {
  const a = make({ id: "a", status: "starting", startedAt: 100 });
  const b = make({ id: "b", status: "quiet", startedAt: 50 });
  const c = make({ id: "c", status: "lost", startedAt: 10 });
  expect(ids(sortSessions([a, b, c], ["c", "a", "b"]))).toEqual([
    "c",
    "a",
    "b",
  ]);
});

it("new sessions come after known ones in the same group, by startedAt then id", () => {
  const a = make({ id: "a" });
  const b = make({ id: "b" });
  const x = make({ id: "x", startedAt: 200 });
  const y = make({ id: "y", startedAt: 100 });
  const z = make({ id: "z", startedAt: 100 });
  expect(ids(sortSessions([x, a, z, b, y], ["a", "b"]))).toEqual([
    "a",
    "b",
    "y",
    "z",
    "x",
  ]);
});

it("unknown ids in previousOrder are ignored", () => {
  const a = make({ id: "a" });
  const b = make({ id: "b" });
  expect(ids(sortSessions([b, a], ["ghost1", "a", "ghost2", "b"]))).toEqual([
    "a",
    "b",
  ]);
});

it("does not change either input", () => {
  const sessions = [
    make({ id: "a", status: "working" }),
    make({ id: "b", status: "needs_you", needsYouSince: 5 }),
    make({ id: "c", status: "lost" }),
  ];
  const previousOrder = ["c", "a", "b"];
  const sessionsCopy = JSON.parse(JSON.stringify(sessions));
  const previousOrderCopy = [...previousOrder];
  sortSessions(sessions, previousOrder);
  expect(sessions).toEqual(sessionsCopy);
  expect(previousOrder).toEqual(previousOrderCopy);
});

it("an empty list returns an empty list", () => {
  expect(sortSessions([], [])).toEqual([]);
});
