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

export interface CardGrid {
  columns: number;
  /** Not all cards fit, even at their smallest. */
  scrolls: boolean;
}

/** As many columns as the user wants, as long as cards can be read. */
export function cardGrid(space: {
  width: number;
  height: number;
  count: number;
  wanted: number;
}): CardGrid {
  const { width, height, count, wanted } = space;
  const readable = Math.floor((width + GAP) / (MIN_WIDTH + GAP));
  const columns = Math.max(1, Math.min(wanted, count, readable));
  const rows = Math.ceil(count / columns);
  const cardHeight = (height - GAP * (rows - 1)) / rows;
  return { columns, scrolls: cardHeight < MIN_HEIGHT };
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
  wanted: number,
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

  return cardGrid({ ...size, count, wanted });
}
