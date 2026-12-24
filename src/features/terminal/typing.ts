/** What is sent at once. The app takes at most 1 MB. */
const PIECE = 100_000;

/**
 * Sends what is typed in the order it was typed: one piece at a time, together
 * with everything that came in meanwhile.
 */
export function typist(send: (text: string) => Promise<void>) {
  let waiting = "";
  let isSending = false;

  async function sendAll() {
    if (isSending) return;
    isSending = true;
    try {
      while (waiting !== "") {
        const piece = firstPiece(waiting);
        waiting = waiting.slice(piece.length);
        await send(piece);
      }
    } catch (error) {
      // Later keys must not arrive without the ones before them.
      waiting = "";
      console.error("The terminal did not take what was typed", error);
    } finally {
      isSending = false;
    }
  }

  return (text: string) => {
    waiting += text;
    void sendAll();
  };
}

/** Never ends between the two halves of a character such as an emoji. */
function firstPiece(text: string): string {
  const piece = text.slice(0, PIECE);
  const isCut = piece.length < text.length && /[\uD800-\uDBFF]$/.test(piece);
  return isCut ? piece.slice(0, -1) : piece;
}
