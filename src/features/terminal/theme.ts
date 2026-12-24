import type { ITheme } from "@xterm/xterm";

const names = [
  "black",
  "red",
  "green",
  "yellow",
  "blue",
  "magenta",
  "cyan",
  "white",
  "brightBlack",
  "brightRed",
  "brightGreen",
  "brightYellow",
  "brightBlue",
  "brightMagenta",
  "brightCyan",
  "brightWhite",
] as const;

/** The terminal draws by itself, so it needs the colors as they are now. */
export function terminalTheme(element: HTMLElement): ITheme {
  const probe = document.createElement("span");
  element.append(probe);
  const color = (name: string) => {
    probe.style.color = `var(--${name})`;
    return getComputedStyle(probe).color;
  };
  const theme: ITheme = {
    background: color("deck"),
    foreground: color("ink"),
    cursor: color("ink"),
    cursorAccent: color("deck"),
    selectionBackground: color("selection"),
  };
  for (const name of names) {
    theme[name] = color(
      `ansi-${name.replace("bright", "bright-").toLowerCase()}`,
    );
  }
  probe.remove();
  return theme;
}

/** Calls back when light or dark changes, by the Mac or by the switch. */
export function watchTheme(onChange: () => void): () => void {
  const dark = window.matchMedia?.("(prefers-color-scheme: dark)");
  dark?.addEventListener("change", onChange);
  const observer = new MutationObserver(onChange);
  observer.observe(document.documentElement, {
    attributeFilter: ["data-theme"],
  });
  return () => {
    dark?.removeEventListener("change", onChange);
    observer.disconnect();
  };
}
