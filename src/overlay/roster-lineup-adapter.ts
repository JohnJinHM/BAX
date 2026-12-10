import { watch, type Ref } from "vue";
import { tr } from "../i18n/vue";
import { useLocalRosterLineup } from "./useLocalRosterLineup";
import { useTeammateMemory } from "./useTeammateMemory";
import { commands } from "../shared/engine";
import type { MatchView } from "../shared/bindings/MatchView";
import type { RosterLineup, RosterMoves } from "../shared/roster-lineup";

export function useRosterLineupAdapter(matchKey: Readonly<Ref<string>>, match: Readonly<Ref<MatchView | null>>,
  owner: Readonly<Ref<number | null>>, onError: (e: unknown) => void, persist = commands.rosterTeammates, memoryKey = matchKey) {
  const local = useLocalRosterLineup(matchKey);
  const memory = useTeammateMemory(memoryKey, match, owner, persist, onError);
  const confirmed = () => { local.applied.value = { ...local.applied.value, sides: {}, names: {} }; };
  watch(() => match.value?.rosterKnown, (known, before) => { if (known && !before) confirmed(); }, { flush: "sync" });
  async function commit(key: string, lineup: RosterLineup, moves: RosterMoves, resetPending = false) {
    if (!key || key !== matchKey.value) throw new Error(tr("对局已变化，请重新打开分队"));
    const official = match.value?.rosterKnown;
    // A reset cancels unresolved moves that the user has now removed from the lineup.
    if (resetPending) memory.clearPending();
    await memory.apply(moves);
    if (!official && match.value?.rosterKnown) { confirmed(); return; }
    await local.commit(key, lineup);
    if (match.value?.rosterKnown && !official) confirmed();
  }
  return { applied: local.applied, pending: memory.pending, saveMemory: memory.apply, remembered: memory.remembered, commit,
    submitLabel: () => tr("应用分队"), dirtyLabel: () => tr("分队已修改 · 待应用") };
}
