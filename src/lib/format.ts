/** Formats how long a session has waited, for example "12m". */
export function formatWait(ms: number): string {
  if (!Number.isFinite(ms) || ms < 0) {
    return "<1m";
  }

  const totalSeconds = Math.floor(ms / 1000);
  const totalMinutes = Math.floor(totalSeconds / 60);
  const totalHours = Math.floor(totalMinutes / 60);
  const totalDays = Math.floor(totalHours / 24);

  if (totalSeconds < 60) {
    return "<1m";
  }
  if (totalMinutes < 60) {
    return `${totalMinutes}m`;
  }
  if (totalHours < 24) {
    return `${totalHours}h`;
  }
  return `${totalDays}d`;
}
