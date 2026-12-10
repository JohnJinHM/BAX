import { computed, ref, watch, type Ref } from "vue";
import type { MatchView } from "../shared/bindings/MatchView";
import { resolveRosterMoves, type RosterMoves } from "../shared/roster-lineup";

const empty = (): RosterMoves => ({ sides: {}, names: {} });
export function useMemoryPicker(key: Readonly<Ref<string>>, match: Readonly<Ref<MatchView | null>>,
  remembered: Readonly<Ref<ReadonlySet<number>>>, persist: (moves: RosterMoves) => Promise<unknown>,
  pending?: Readonly<Ref<RosterMoves>>) {
  const opened = ref(false), saving = ref(false), draft = ref(empty());
  const resolved = computed(() => match.value ? resolveRosterMoves(match.value, draft.value) : empty());
  let generation = 0;
  function close() { generation++; opened.value = false; saving.value = false; draft.value = empty(); }
  watch(key, close, { flush: "sync" });
  function open(seed: RosterMoves = empty()) {
    if (!key.value) return;
    draft.value = { sides: { ...seed.sides }, names: { ...seed.names } }; opened.value = true;
  }
  function baseline(row: number | string) {
    return typeof row === "number"
      ? (pending?.value.sides[row] ?? (remembered.value.has(row) ? "ally" : "enemy")) === "ally"
      : pending?.value.names[row] === "ally";
  }
  function checked(row: number | string) {
    const m = resolved.value;
    return typeof row === "number" && Object.hasOwn(m.sides,row) ? m.sides[row] === "ally"
      : typeof row === "string" && Object.hasOwn(m.names,row) ? m.names[row] === "ally" : baseline(row);
  }
  function toggle(row: number | string) {
    if (!key.value || saving.value) return;
    opened.value = true;
    const next = !checked(row), moves = { sides: { ...resolved.value.sides }, names: { ...resolved.value.names } };
    if (typeof row === "number") {
      if (next === baseline(row)) delete moves.sides[row]; else moves.sides[row] = next ? "ally" : "enemy";
    } else if (next === baseline(row)) delete moves.names[row];
    else moves.names = { ...moves.names, [row]: next ? "ally" : "enemy" };
    draft.value = moves;
  }
  async function save() {
    if (!opened.value || saving.value || !key.value) return;
    const gen = generation; saving.value = true;
    try { await persist(resolved.value); if (gen === generation) close(); }
    finally { if (gen === generation) saving.value = false; }
  }
  return { opened, saving, resolved, checked, toggle, open, close, save };
}
