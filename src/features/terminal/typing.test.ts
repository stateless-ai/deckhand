import { expect, it, vi } from "vitest";
import { typist } from "./typing";

it("sends keys in order, one piece at a time", async () => {
  const sent: string[] = [];
  const done: (() => void)[] = [];
  const type = typist((text) => {
    sent.push(text);
    return new Promise((resolve) => done.push(resolve));
  });
  type("a");
  type("b");
  type("c");
  expect(sent).toEqual(["a"]);
  done.shift()?.();
  await vi.waitFor(() => expect(sent).toEqual(["a", "bc"]));
  done.shift()?.();
  await Promise.resolve();
  expect(sent).toEqual(["a", "bc"]);
});

it("cuts a long text without breaking characters", async () => {
  const sent: string[] = [];
  const type = typist(async (text) => {
    sent.push(text);
  });
  const text = `${"x".repeat(99_999)}🚀${"y".repeat(150_000)}`;
  type(text);
  await vi.waitFor(() => expect(sent.join("")).toBe(text));
  expect(sent.length).toBeGreaterThan(1);
  for (const piece of sent) expect(piece).not.toMatch(/[\uD800-\uDBFF]$/);
});

it("drops the rest when the terminal is gone, and goes on afterwards", async () => {
  const complain = vi.spyOn(console, "error").mockImplementation(() => {});
  const sent: string[] = [];
  let isGone = true;
  const type = typist(async (text) => {
    if (isGone) throw new Error("gone");
    sent.push(text);
  });
  type("a");
  type("b");
  await vi.waitFor(() => expect(complain).toHaveBeenCalledOnce());
  isGone = false;
  type("c");
  await vi.waitFor(() => expect(sent).toEqual(["c"]));
  complain.mockRestore();
});
