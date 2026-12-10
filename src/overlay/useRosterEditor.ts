import { computed, ref, watch, type Ref } from "vue";
import type { MatchView } from "../shared/bindings/MatchView";
import type { OverlayItem } from "../shared/roster";
import { autoRosterLineup, copyRosterLineup, countryField, movableRosterRow, moveRosterRow,
  type LineupRow, type RosterCountry, type RosterLineup, type RosterMoves, type RosterSide } from "../shared/roster-lineup";

export function useRosterEditor(match: Readonly<Ref<MatchView | null>>, key: Readonly<Ref<string>>,
  rows: Readonly<Ref<OverlayItem[]>>, adapter: { applied: Readonly<Ref<RosterLineup>>; commit(key: string, lineup: RosterLineup, moves: RosterMoves, resetPending: boolean): Promise<void> }) {
  const editing = ref(false), busy = ref(false), draft = ref(autoRosterLineup());
  const moves = ref<RosterMoves>({ names: {}, sides: {} });
  let resetPending = false;
  const chosen = ref<string | null>(null), hoverSide = ref<RosterSide | null>(null);
  const selected = computed(() => rows.value.find((i): i is LineupRow =>
    i.kind === "player" && i.key === chosen.value && movableRosterRow(i)));
  const active = computed(() => editing.value ? draft.value : adapter.applied.value);
  const dirty = computed(() => {
    const a = draft.value, b = adapter.applied.value;
    const same = (x: Record<string, RosterSide>, y: Record<string, RosterSide>) =>
      Object.keys(x).length === Object.keys(y).length && Object.keys(x).every(k => Object.hasOwn(y, k) && x[k] === y[k]);
    return !!(Object.keys(moves.value.sides).length || Object.keys(moves.value.names).length)
      || a.allyCountry !== b.allyCountry || a.enemyCountry !== b.enemyCountry || !same(a.sides, b.sides) || !same(a.names, b.names);
  });
  let generation = 0;
  let drag: { row: string; pointer: number; x: number; y: number; moving: boolean } | null = null;
  let consumed = false;
  function clearDrag() { drag = null; hoverSide.value = null; }
  function close() {
    generation++; editing.value = false; busy.value = false; chosen.value = null; clearDrag();
  }
  watch(key, close, { flush: "sync" });
  function begin() {
    if (!key.value) return;
    resetPending = false;
    moves.value = { names: {}, sides: {} };
    draft.value = copyRosterLineup(adapter.applied.value); chosen.value = null; editing.value = true;
  }
  function reset() {
    if (busy.value) return;
    resetPending = true;
    moves.value = { names: {}, sides: {} };
    draft.value = autoRosterLineup(); chosen.value = null; clearDrag();
  }
  function country(side: RosterSide | null, value: RosterCountry) {
    if (side && editing.value && !busy.value) draft.value[countryField(side)] = value;
  }
  function move(side: RosterSide | null) {
    if (!match.value || !selected.value || !side || !editing.value || busy.value) return;
    const row = selected.value;
    if (row.player) moves.value.sides[row.player.id] = side;
    else moves.value.names = { ...moves.value.names, [row.name]: side };
    draft.value = moveRosterRow(match.value, draft.value, row, side); chosen.value = null;
  }
  async function submit() {
    if (!editing.value || busy.value || !key.value) return;
    const gen = generation;
    busy.value = true;
    try {
      await adapter.commit(key.value, copyRosterLineup(draft.value), { names: { ...moves.value.names }, sides: { ...moves.value.sides } }, resetPending);
      if (gen === generation) close();
    } catch (err) { if (gen === generation) throw err; }
    finally { if (gen === generation) busy.value = false; }
  }
  function pick(e: MouseEvent, row: LineupRow) {
    if (busy.value || !movableRosterRow(row)) return;
    if (!consumed || e.detail === 0) chosen.value = chosen.value === row.key ? null : row.key;
    consumed = false;
  }
  function grab(e: PointerEvent, row: LineupRow) {
    if (!e.isPrimary || e.button !== 0 || busy.value || !movableRosterRow(row)) return;
    consumed = false;
    drag = { row: row.key, pointer: e.pointerId, x: e.clientX, y: e.clientY, moving: false };
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }
  function hit(e: PointerEvent): RosterSide | null {
    const target = document.elementFromPoint(e.clientX, e.clientY)?.closest<HTMLElement>("[data-drop-side]")?.dataset.dropSide;
    return target === "ally" || target === "enemy" ? target : null;
  }
  function glide(e: PointerEvent) {
    if (!drag || drag.pointer !== e.pointerId) return;
    if (!drag.moving && Math.hypot(e.clientX - drag.x, e.clientY - drag.y) > 5) {
      drag.moving = true; chosen.value = drag.row;
    }
    if (drag.moving) hoverSide.value = hit(e);
  }
  function release(e: PointerEvent) {
    if (!drag || drag.pointer !== e.pointerId) return;
    if (drag.moving) { move(hit(e)); consumed = true; chosen.value = null; }
    clearDrag();
  }
  return { editing, busy, selected, chosen, hoverSide, active, dirty, begin, close, reset, country, move, submit,
    pick, grab, glide, release, clearDrag };
}
