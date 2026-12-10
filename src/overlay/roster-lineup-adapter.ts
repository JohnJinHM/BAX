import type { Ref } from "vue";
import { tr } from "../i18n/vue";
import { useLocalRosterLineup } from "./useLocalRosterLineup";

export function useRosterLineupAdapter(matchKey: Readonly<Ref<string>>) {
  return { ...useLocalRosterLineup(matchKey), submitLabel: () => tr("应用分队"), dirtyLabel: () => tr("分队已修改 · 待应用") };
}
