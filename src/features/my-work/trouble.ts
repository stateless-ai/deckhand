import type { Trouble } from "../../lib/my-work";

/** What to tell the user, and the command that fixes it, if there is one. */
export function troubleText(trouble: Trouble): {
  text: string;
  command: string | null;
} {
  switch (trouble.kind) {
    case "missing":
      return {
        text: "GitHub's command line tool is not installed.",
        command: "brew install gh",
      };
    case "signed_out":
      return {
        text: "You are not signed in to GitHub.",
        command: "gh auth login",
      };
    case "limited":
      return {
        text: "GitHub was asked too often. It works again within an hour.",
        command: null,
      };
    case "offline":
      return { text: "GitHub cannot be reached.", command: null };
    case "too_slow":
      return { text: "GitHub took too long to answer.", command: null };
    case "settings":
      return {
        text: `Nothing is shown, because ${trouble.reason}.`,
        command: null,
      };
    case "other":
      return {
        text: `GitHub did not answer: ${trouble.reason}`,
        command: null,
      };
  }
}
