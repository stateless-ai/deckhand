import { expect, it } from "vitest";
import { sessionSchema, statusSchema, toolSchema } from "../lib/session";
import { demoSessions } from "./sessions";

const now = 1_800_000_000_000;
const sessions = demoSessions(now);

it("every session passes sessionSchema", () => {
  for (const session of sessions) {
    expect(sessionSchema.safeParse(session).success).toBe(true);
  }
});

it("all seven statuses and both tools appear", () => {
  const statuses = new Set(sessions.map((s) => s.status));
  expect(statuses.size).toBe(statusSchema.options.length);
  for (const status of statusSchema.options) {
    expect(statuses.has(status)).toBe(true);
  }
  const tools = new Set(sessions.map((s) => s.tool));
  expect(tools.size).toBe(toolSchema.options.length);
  for (const tool of toolSchema.options) {
    expect(tools.has(tool)).toBe(true);
  }
});

it("ids are unique, and so are subagent ids", () => {
  const ids = sessions.map((s) => s.id);
  expect(new Set(ids).size).toBe(ids.length);
  const subagentIds = sessions.flatMap((s) => s.subagents.map((a) => a.id));
  expect(new Set(subagentIds).size).toBe(subagentIds.length);
});

it("needsYouSince is set exactly when the status is needs_you", () => {
  for (const s of sessions) {
    expect(s.needsYouSince === null).toBe(s.status !== "needs_you");
  }
});

it("startedAt is at most updatedAt, which is at most now", () => {
  for (const s of sessions) {
    expect(s.startedAt).toBeLessThanOrEqual(s.updatedAt);
    expect(s.updatedAt).toBeLessThanOrEqual(now);
  }
});

it("the same now gives equal results", () => {
  expect(demoSessions(now)).toEqual(sessions);
});

it("demo-9 has 8 subagents and a title of at least 90 characters", () => {
  const demo9 = sessions.find((s) => s.id === "demo-9");
  expect(demo9).toBeDefined();
  if (!demo9) return;
  expect(demo9.subagents).toHaveLength(8);
  expect(demo9.title.length).toBeGreaterThanOrEqual(90);
});
