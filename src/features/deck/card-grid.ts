import {
  type CSSProperties,
  type RefObject,
  useLayoutEffect,
  useState,
} from "react";

/** In pixels. Smaller cards could not be read, so then the deck scrolls. */
const MIN_WIDTH = 270;
const MIN_HEIGHT = 230;

/** The same as `--deck-gap`. */
const GAP = 10;

/** Width by height. Wide enough for text, high enough for several lines. */
const BEST_SHAPE = 1.4;

export interface CardGrid {
  columns: number;
  /** Not all cards fit, even at their smallest. */
  scrolls: boolean;
}

/** The columns that let equal cards fill the space best. */
export function cardGrid(space: {
  width: number;
  height: number;
  count: number;
  /** The most columns the user wants. */
  most: number;
}): CardGrid {
  const { width, height, count, most } = space;
  let widest = 1;
  let best: { columns: number; empty: number; misshape: number } | null = null;
  for (let columns = 1; columns <= Math.min(most, count); columns += 1) {
    const cardWidth = (width - GAP * (columns - 1)) / columns;
    if (columns > 1 && cardWidth < MIN_WIDTH) break;
    widest = columns;
    const rows = Math.ceil(count / columns);
    const cardHeight = (height - GAP * (rows - 1)) / rows;
    if (cardHeight < MIN_HEIGHT) continue;
    const empty = 1 - count / (rows * columns);
    const misshape = Math.abs(Math.log(cardWidth / cardHeight / BEST_SHAPE));
    const isBetter =
      best === null ||
      empty < best.empty ||
      (empty === best.empty && misshape < best.misshape);
    if (isBetter) best = { columns, empty, misshape };
  }
  return { columns: best?.columns ?? widest, scrolls: best === null };
}

/** Every card gets the same size, whatever is in it. */
export function gridStyle({ columns, scrolls }: CardGrid): CSSProperties {
  return {
    gridTemplateColumns: `repeat(${columns}, minmax(0, 1fr))`,
    gridAutoRows: scrolls ? MIN_HEIGHT : "minmax(0, 1fr)",
    // Without a fixed height, rows would grow with the text in them.
    height: scrolls ? undefined : "100%",
  };
}

/** The grid for `count` cards in `room`, also after it resizes. */
export function useCardGrid(
  room: RefObject<HTMLElement | null>,
  count: number,
  most: number,
): CardGrid {
  const [size, setSize] = useState({ width: 0, height: 0 });

  useLayoutEffect(() => {
    const element = room.current;
    if (!element) return;
    const measure = () => {
      const style = getComputedStyle(element);
      const padding = (...sides: string[]) =>
        sides.reduce((sum, side) => sum + (Number.parseFloat(side) || 0), 0);
      const width =
        element.clientWidth - padding(style.paddingLeft, style.paddingRight);
      const height =
        element.clientHeight - padding(style.paddingTop, style.paddingBottom);
      setSize((old) =>
        old.width === width && old.height === height ? old : { width, height },
      );
    };
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    return () => observer.disconnect();
  }, [room]);

  return cardGrid({ ...size, count, most });
}
