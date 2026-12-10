import { shallowRef, watch, type Ref } from "vue";
import { tr } from "../i18n/vue";
import { autoRosterLineup, copyRosterLineup, type RosterLineup } from "../shared/roster-lineup";

/** In-memory view, never written back to game snapshots, history or settings. */
export function useLocalRosterLineup(key: Readonly<Ref<string>>) {
  const applied = shallowRef(autoRosterLineup());
  watch(key, () => { applied.value = autoRosterLineup(); }, { flush: "sync" });
  async function commit(matchKey: string, lineup: RosterLineup) {
    if (!matchKey || key.value !== matchKey) throw new Error(tr("对局已变化，请重新打开分队"));
    applied.value = copyRosterLineup(lineup);
  }
  return { applied, commit };
}
