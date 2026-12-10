/** Same-origin WebViews share storage events. SQLite remains the source of truth. */
export const teammateSignal = "bax:roster-teammates-changed";
export function announceTeammateChange(owner: number) {
  if (typeof window === "undefined") return;
  window.localStorage.setItem(teammateSignal, JSON.stringify([owner, crypto.randomUUID()]));
}
