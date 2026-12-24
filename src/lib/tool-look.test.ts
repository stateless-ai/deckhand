import { expect, it } from "vitest";
import { agentName } from "./tool-look";

it("names the desktop app when a session runs in it", () => {
  const inApp = (kind: "claude" | "codex" | "terminal") => ({ kind, app: "X" });
  expect(agentName("claude", inApp("claude"))).toBe("Claude desktop");
  expect(agentName("codex", inApp("codex"))).toBe("Codex desktop");
  expect(agentName("claude", inApp("terminal"))).toBe("Claude Code");
  expect(agentName("claude", null)).toBe("Claude Code");
  // Codex in a terminal inside the Claude app is not Claude.
  expect(agentName("codex", inApp("claude"))).toBe("Codex");
});
