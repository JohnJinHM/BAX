import { watch, type Ref } from "vue";
import { tr } from "../i18n/vue";
import { useLocalRosterLineup } from "./useLocalRosterLineup";
import { useTeammateMemory } from "./useTeammateMemory";
import { commands } from "../shared/engine";
import type { MatchView } from "../shared/bindings/MatchView";
import type { RosterLineup, RosterMoves } from "../shared/roster-lineup";

export function useRosterLineupAdapter(matchKey: Readonly<Ref<string>>, match: Readonly<Ref<MatchView | null>>,
  owner: Readonly<Ref<number | null>>, onError: (e: unknown) => void) {
  const local = useLocalRosterLineup(matchKey);
  const memory = useTeammateMemory(matchKey, match, owner, commands.rosterTeammates, onError);
  const confirmed = () => { local.applied.value = { ...local.applied.value, sides: {}, names: {} }; };
  watch(() => match.value?.rosterKnown, (known, before) => { if (known && !before) confirmed(); }, { flush: "sync" });
  async function commit(key: string, lineup: RosterLineup, moves: RosterMoves) {
    if (!key || key !== matchKey.value) throw new Error(tr("对局已变化，请重新打开分队"));
    const official = match.value?.rosterKnown;
    // A reset cancels unresolved moves that the user has now removed from the lineup.
    memory.clearPending();
    await memory.apply({ sides: moves.sides, names: { ...lineup.names, ...moves.names } });
    await local.commit(key, lineup);
    if (match.value?.rosterKnown && !official) confirmed();
  }
  return { applied: local.applied, remembered: memory.remembered, commit,
    submitLabel: () => tr("应用分队"), dirtyLabel: () => tr("分队已修改 · 待应用") };
}
