import { cleanup, render } from "@testing-library/react";
import { useRef } from "react";
import { afterEach, expect, it, vi } from "vitest";
import { useSlide } from "./use-slide";

function List({ ids }: { ids: string[] }) {
  const list = useRef<HTMLUListElement>(null);
  useSlide(list, ids.join());
  return (
    <ul ref={list}>
      {ids.map((id) => (
        <li key={id} data-id={id} />
      ))}
    </ul>
  );
}

const animate = vi.fn();

/** Swaps two cards, each 100 px high, and returns how many slides began. */
function slidesAfterSwap(hidden: boolean): number {
  animate.mockClear();
  Element.prototype.animate = animate;
  vi.spyOn(document, "hidden", "get").mockReturnValue(hidden);
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(
    function (this: Element) {
      const siblings = Array.from(this.parentElement?.children ?? []);
      return new DOMRect(0, siblings.indexOf(this) * 100, 100, 100);
    },
  );
  const { rerender } = render(<List ids={["a", "b"]} />);
  rerender(<List ids={["b", "a"]} />);
  return animate.mock.calls.length;
}

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  Reflect.deleteProperty(Element.prototype, "animate");
});

it("slides cards that moved", () => {
  expect(slidesAfterSwap(false)).toBe(2);
});

it("does not slide while the window is covered, where slides would freeze", () => {
  expect(slidesAfterSwap(true)).toBe(0);
});
