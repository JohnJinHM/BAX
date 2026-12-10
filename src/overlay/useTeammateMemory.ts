import { shallowRef, watch, type Ref } from "vue";
import type { MatchView } from "../shared/bindings/MatchView";
import { resolveRosterMoves, type RosterMoves } from "../shared/roster-lineup";

const empty = (): RosterMoves => ({ sides: {}, names: {} });
type ReadRef<T> = Readonly<Ref<T>>;

/** Persist explicit gestures only. Unidentified names stay inside the live match. */
export function useTeammateMemory(key: ReadRef<string>, match: ReadRef<MatchView | null>, owner: ReadRef<number | null>,
  store: (owner: number, changes: Record<number, boolean>) => Promise<number[]>, onError: (e: unknown) => void) {
  const remembered = shallowRef<ReadonlySet<number>>(new Set());
  let pending = empty();
  let writes: Promise<unknown> = Promise.resolve();
  function sync(account: number, changes: RosterMoves["sides"]) {
    const flags = Object.fromEntries(Object.entries(changes).map(([id, side]) => [id, side === "ally"]));
    // Keep a slow startup read from replacing a more recent edit.
    const next = writes.then(async () => {
      const ids = await store(account, flags);
      if (account === owner.value) remembered.value = new Set(ids);
    });
    writes = next.catch(() => {});
    return next;
  }
  watch(key, () => { pending = empty(); }, { flush: "sync" });
  watch(owner, () => { remembered.value = new Set(); }, { flush: "sync" });
  watch([key, owner], ([live, account]) => {
    if (live && account) void sync(account, {}).catch(onError);
  }, { immediate: true });
  async function apply(moves: RosterMoves) {
    const current = match.value, live = key.value;
    if (!current || !live) return;
    const merged = resolveRosterMoves(current, {
      names: { ...pending.names, ...moves.names }, sides: { ...pending.sides, ...moves.sides },
    });
    if (!owner.value) { pending = merged; return; }
    pending = { names: merged.names, sides: {} };
    if (Object.keys(merged.sides).length) await sync(owner.value, merged.sides);
  }
  // Also accept an unambiguous ID arriving after the user pressed Apply.
  watch([match, owner], () => {
    if (owner.value && (Object.keys(pending.names).length || Object.keys(pending.sides).length)) {
      void apply(empty()).catch(onError);
    }
  });
  return { remembered, apply, clearPending: () => { pending = empty(); } };
}
