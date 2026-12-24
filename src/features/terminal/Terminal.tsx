import { FitAddon } from "@xterm/addon-fit";
import { WebLinksAddon } from "@xterm/addon-web-links";
import { Terminal as Screen } from "@xterm/xterm";
import "@xterm/xterm/css/xterm.css";
import { useEffect, useRef, useState } from "react";
import {
  closeTerminal,
  openTerminal,
  problemFrom,
  resizeTerminal,
  writeTerminal,
} from "../../lib/agents";
import { openWebLink } from "../../lib/open-link";
import { firstColumn, firstRow } from "./part";
import { terminalTheme, watchTheme } from "./theme";
import { typist } from "./typing";

/** Resizing a window changes the size many times a second. */
const SETTLE_MS = 60;

const FONT_SIZE = 12;

function complain(error: unknown) {
  console.error("A terminal did not follow", error);
}

/**
 * The live terminal of an agent. It is only connected while it can be seen,
 * and the agent does not notice either way.
 */
export function Terminal({
  agent,
  outside,
  label,
  onLeave,
}: {
  agent: string;
  /** The size of its window outside Deckhand. The card shows a part of it. */
  outside: { columns: number; rows: number } | null;
  label: string;
  /** Command-Escape was pressed. Every other key belongs to the agent. */
  onLeave: () => void;
}) {
  const box = useRef<HTMLDivElement>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const leave = useRef(onLeave);
  useEffect(() => {
    leave.current = onLeave;
  });

  const columns = outside?.columns ?? null;
  const rows = outside?.rows ?? null;
  const size = useRef({ columns, rows });
  const arrangeNow = useRef(() => {});

  useEffect(() => {
    const element = box.current;
    if (!element) return;

    const screen = new Screen({
      allowProposedApi: false,
      cursorBlink: false,
      fontFamily: "ui-monospace, Menlo, monospace",
      fontSize: FONT_SIZE,
      // tmux keeps the history.
      scrollback: 0,
      macOptionClickForcesSelection: true,
      theme: terminalTheme(element),
      linkHandler: { activate: (_, url) => openWebLink(url) },
    });
    const fit = new FitAddon();
    screen.loadAddon(fit);
    screen.loadAddon(new WebLinksAddon((_, url) => openWebLink(url)));
    screen.open(element);
    screen.textarea?.setAttribute("aria-label", label);

    /** The user looks at another part than the one that is shown by itself. */
    let isLookingAround = false;
    let isTyping = false;

    /** The size of a character, or null while there is nothing to see. */
    function cell() {
      const drawn = element?.querySelector(".xterm-screen");
      if (!drawn || drawn.clientHeight === 0) return null;
      return {
        width: drawn.clientWidth / screen.cols,
        height: drawn.clientHeight / screen.rows,
      };
    }

    /** Shows the part that matters of a screen larger than the card. */
    function follow() {
      const size = cell();
      if (!element || !size || isLookingAround) return;
      const { active } = screen.buffer;
      const hasText = Array.from(
        { length: screen.rows },
        (_, row) => active.getLine(row)?.translateToString(true).trim() !== "",
      );
      const rows = Math.floor(element.clientHeight / size.height);
      const columns = Math.floor(element.clientWidth / size.width);
      element.scrollTop = firstRow(hasText, rows, isTyping) * size.height;
      const column = isTyping ? firstColumn(active.cursorX, columns) : 0;
      element.scrollLeft = column * size.width;
    }

    /** As large as the card, or as the window outside. */
    function arrange() {
      const { columns, rows } = size.current;
      if (columns === null || rows === null) fit.fit();
      else screen.resize(columns, rows);
      isLookingAround = false;
      follow();
    }
    arrangeNow.current = arrange;

    /** Counts connections, so a late answer to an old one is recognised. */
    let current = 0;
    let view: number | null = null;
    let isWanted = false;

    async function connect() {
      current += 1;
      const mine = current;
      arrange();
      const size = { columns: screen.cols, rows: screen.rows };
      screen.reset();
      try {
        const opened = await openTerminal(agent, size, (bytes) => {
          if (mine !== current) return;
          if (bytes.length > 0) {
            screen.write(bytes, follow);
            return;
          }
          // Its card leaves in a moment, if the agent has ended.
          current += 1;
          view = null;
          setProblem("This terminal has closed");
        });
        if (mine !== current) {
          await closeTerminal(opened);
          return;
        }
        view = opened;
        setProblem(null);
        // It may have been resized while it was opening.
        if (screen.cols !== size.columns || screen.rows !== size.rows) resize();
      } catch (error) {
        if (mine === current) setProblem(problemFrom(error));
      }
    }

    function disconnect() {
      current += 1;
      if (view !== null) closeTerminal(view).catch(complain);
      view = null;
    }

    function resize() {
      if (view === null) return;
      const size = { columns: screen.cols, rows: screen.rows };
      resizeTerminal(view, size).catch(complain);
    }

    const type = typist(async (text) => {
      if (view !== null) await writeTerminal(view, text);
    });
    screen.onData(type);
    const listening = new AbortController();
    const { signal } = listening;
    const setTyping = (now: boolean) => {
      isTyping = now;
      follow();
    };
    element.addEventListener("focusin", () => setTyping(true), { signal });
    element.addEventListener("focusout", () => setTyping(false), { signal });
    const onType = () => {
      isLookingAround = false;
      follow();
    };
    element.addEventListener("keydown", onType, { signal, capture: true });
    element.addEventListener("paste", onType, { signal, capture: true });
    // First over the part of the screen that is not shown, then through the
    // agent's own history.
    screen.attachCustomWheelEventHandler((event) => {
      const { scrollTop, scrollLeft } = element;
      const height = cell()?.height ?? 1;
      const step = event.deltaMode === WheelEvent.DOM_DELTA_LINE ? height : 1;
      element.scrollBy(event.deltaX * step, event.deltaY * step);
      const hasMoved =
        element.scrollTop !== scrollTop || element.scrollLeft !== scrollLeft;
      if (!hasMoved) return true;
      isLookingAround = true;
      event.preventDefault();
      event.stopPropagation();
      return false;
    });
    screen.onResize(resize);
    screen.attachCustomKeyEventHandler((event) => {
      if (event.metaKey) {
        if (event.key === "Escape" && event.type === "keydown") leave.current();
        // Copy, paste and the rest of the menu.
        return false;
      }
      // A plain Return would send the prompt instead of starting a new line.
      if (event.key === "Enter" && event.shiftKey) {
        if (event.type === "keydown") {
          event.preventDefault();
          type("\u001b\r");
        }
        return false;
      }
      return true;
    });

    let isInView = false;
    function update() {
      const wants = isInView && !document.hidden;
      if (wants === isWanted) return;
      isWanted = wants;
      if (wants) void connect();
      else disconnect();
    }
    const inView = new IntersectionObserver((entries) => {
      isInView = entries[entries.length - 1]?.isIntersecting ?? false;
      update();
    });
    inView.observe(element);
    document.addEventListener("visibilitychange", update);

    let settling: ReturnType<typeof setTimeout> | undefined;
    const resized = new ResizeObserver(() => {
      clearTimeout(settling);
      settling = setTimeout(arrange, SETTLE_MS);
    });
    resized.observe(element);

    const stopTheme = watchTheme(() => {
      screen.options.theme = terminalTheme(element);
    });

    return () => {
      arrangeNow.current = () => {};
      listening.abort();
      stopTheme();
      clearTimeout(settling);
      resized.disconnect();
      inView.disconnect();
      document.removeEventListener("visibilitychange", update);
      disconnect();
      screen.dispose();
    };
  }, [agent, label]);

  useEffect(() => {
    size.current = { columns, rows };
    arrangeNow.current();
  }, [columns, rows]);

  return (
    <div className="relative h-full overflow-hidden rounded-card bg-deck p-1">
      <div ref={box} className="h-full overflow-hidden" />
      {problem !== null && (
        <p
          role="alert"
          className="absolute inset-x-0 top-0 bg-card p-2 text-small text-error"
        >
          {problem}
        </p>
      )}
    </div>
  );
}
