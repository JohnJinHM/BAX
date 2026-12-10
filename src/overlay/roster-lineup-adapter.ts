import { computed, watch, type Ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { tr } from "../i18n/vue";
import { useAir } from "../shared/air";
import { useSnapshot } from "../shared/engine";
import { useSetting } from "../shared/settings";
import { autoRosterLineup, type RosterLineup } from "../shared/roster-lineup";
import { useLocalRosterLineup } from "./useLocalRosterLineup";

export function useRosterLineupAdapter(matchKey: Readonly<Ref<string>>) {
  const local = useLocalRosterLineup(matchKey);
  const snapshot = useSnapshot();
  const settings = useSetting(snapshot, "ui.overlay");
  const air = useAir();
  const predict = computed(() => {
    const mode = snapshot.value?.current?.mode;
    return !!matchKey.value && settings.value.airPredictionEnabled && (mode === "ranked" || mode === "unknown");
  });
  const current = computed(() => air.value?.enemy.matchKey === matchKey.value ? air.value.enemy : null);
  const automatic = autoRosterLineup();
  const applied = computed(() => predict.value ? current.value?.lineup ?? automatic : local.applied.value);

  async function commit(key: string, lineup: RosterLineup) {
    if (!key || key !== matchKey.value) throw Error(tr("对局已变化，请重新打开分队"));
    if (!predict.value) return local.commit(key, lineup);
    const revision = await invoke<number>("set_air_lineup", { matchKey: key, lineup });
    // The command queues a match-scoped revision. Keep the draft open until that
    // revision is visible, including when the event arrives before invoke resolves.
    await new Promise<void>((resolve, reject) => {
      const finish = (error?: string) => {
        stop(); window.clearTimeout(timeout);
        if (error) reject(Error(error)); else resolve();
      };
      const check = () => {
        if (matchKey.value !== key || !predict.value) finish(tr("对局已变化，请重新打开分队"));
        else if (current.value && current.value.revision >= revision) finish();
      };
      const stop = watch([current, matchKey, predict], check);
      const timeout = window.setTimeout(() => finish(tr("尚未收到预测结果，可重试。")), 15000);
      check();
    });
  }
  return { applied, commit, submitLabel: () => predict.value ? tr("刷新预测") : tr("应用分队"),
    dirtyLabel: () => predict.value ? tr("分队已修改 · 预测待刷新") : tr("分队已修改 · 待应用") };
}
