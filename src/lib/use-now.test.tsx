import { act, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { formatWait } from "./format";
import { useNow } from "./use-now";

const start = 1_800_000_000_000;

const drawn = vi.fn();

function Label() {
  const label = useNow((now) => formatWait(now - start));
  drawn();
  return <span>{label}</span>;
}

beforeEach(() => {
  drawn.mockClear();
  vi.useFakeTimers();
  vi.setSystemTime(start);
});

afterEach(() => {
  vi.useRealTimers();
});

it("updates the label, and redraws only when it changes", () => {
  const { unmount } = render(<Label />);
  expect(screen.getByText("<1m")).toBeInTheDocument();
  const before = drawn.mock.calls.length;

  act(() => vi.advanceTimersByTime(50_000));
  expect(drawn).toHaveBeenCalledTimes(before);

  act(() => vi.advanceTimersByTime(10_000));
  expect(screen.getByText("1m")).toBeInTheDocument();
  expect(drawn).toHaveBeenCalledTimes(before + 1);

  unmount();
  expect(vi.getTimerCount()).toBe(0);
});
