import { act, cleanup, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { loadWork, type Work } from "../../lib/my-work";
import { useWork } from "./use-work";

vi.mock("../../lib/my-work", async (original) => ({
  ...(await original<typeof import("../../lib/my-work")>()),
  loadWork: vi.fn(),
}));

const load = vi.mocked(loadWork);
const work: Work = { rows: [], more: false };

beforeEach(() => {
  vi.useFakeTimers();
  load.mockReset();
});
afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

const settle = () => act(() => vi.advanceTimersByTimeAsync(0));

it("loads at once, every 5 minutes and when asked, but never twice at a time", async () => {
  load.mockResolvedValue(work);
  const { result, unmount } = renderHook(() => useWork("mine"));
  expect(result.current).toMatchObject({ work: null, loading: true });
  act(() => result.current.refresh());
  expect(load).toHaveBeenCalledTimes(1);
  expect(load).toHaveBeenCalledWith("mine");
  await settle();
  expect(result.current).toMatchObject({ work, trouble: null, loading: false });

  act(() => result.current.refresh());
  expect(load).toHaveBeenCalledTimes(2);
  await act(() => vi.advanceTimersByTimeAsync(5 * 60_000));
  expect(load).toHaveBeenCalledTimes(3);
  unmount();
  await vi.advanceTimersByTimeAsync(10 * 60_000);
  expect(load).toHaveBeenCalledTimes(3);
});

it("keeps the last list and its time when GitHub does not answer", async () => {
  load.mockResolvedValueOnce(work).mockRejectedValueOnce({ kind: "offline" });
  const { result } = renderHook(() => useWork("reviews"));
  await settle();
  const { at } = result.current;
  await act(() => vi.advanceTimersByTimeAsync(60_000));
  act(() => result.current.refresh());
  await settle();
  expect(result.current).toMatchObject({
    work,
    at,
    trouble: { kind: "offline" },
    loading: false,
  });
});

it.each([
  { kind: "missing" },
  { kind: "signed_out" },
  { kind: "settings", reason: "broken" },
])("shows no old list when it is $kind", async (trouble) => {
  load.mockResolvedValueOnce(work).mockRejectedValueOnce(trouble);
  const { result } = renderHook(() => useWork("issues"));
  await settle();
  act(() => result.current.refresh());
  await settle();
  expect(result.current).toMatchObject({ work: null, at: null, trouble });
});

it("shows something even when the answer makes no sense", async () => {
  vi.spyOn(console, "error").mockImplementation(() => {});
  load.mockRejectedValueOnce(new Error("boom"));
  const { result } = renderHook(() => useWork("mine"));
  await settle();
  expect(result.current.trouble?.kind).toBe("other");
});
