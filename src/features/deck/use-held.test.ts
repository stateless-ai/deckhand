import { renderHook } from "@testing-library/react";
import { expect, it } from "vitest";
import { useHeld } from "./use-held";

it("keeps the last value while held, then catches up", () => {
  const { result, rerender } = renderHook(
    ({ value, held }) => useHeld(value, held),
    { initialProps: { value: "a", held: false } },
  );
  expect(result.current).toBe("a");
  rerender({ value: "b", held: true });
  expect(result.current).toBe("a");
  rerender({ value: "c", held: true });
  expect(result.current).toBe("a");
  rerender({ value: "c", held: false });
  expect(result.current).toBe("c");
  rerender({ value: "d", held: true });
  expect(result.current).toBe("c");
});
