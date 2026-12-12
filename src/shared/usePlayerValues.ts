import { computed, onScopeDispose, shallowRef, watch } from "vue";
import { playerArchiveRevision } from "./player-archive";
import { useSnapshot } from "./engine";

/**
 * 按页面上的玩家批量读本地统计。新战报入库后刷新，丢弃旧请求的结果。
 * 统计还依赖别的本地数据（如玩家资料）时，用 `revision` 给出它的版本，变化后重读。
 */
export function usePlayerValues<T>(playerIds: () => number[], load: (ids: number[]) => Promise<Partial<Record<number, T>>>, revision?: () => unknown) {
  const snapshot = useSnapshot();
  const values = shallowRef<Partial<Record<number, T>>>({});
  const ids = computed(() => [...new Set(playerIds())].sort((a, b) => a - b));
  const stamp = (id: number) => playerArchiveRevision(snapshot.value?.archive, id);
  // 只保留当前列表。无统计也是有效结果；翻页和归档时复用仍有效的在途请求。
  const tracked = new Map<number, { stamp: number; batch: number }>();
  let batch = 0;
  onScopeDispose(() => tracked.clear());
  watch([
    () => ids.value.map(id => id + ":" + stamp(id)).join(","),
    () => revision?.(),
  ], async ([, extra], previous) => {
    if (extra !== previous?.[1]) tracked.clear();
    const visible = new Set(ids.value);
    for (const id of tracked.keys()) if (!visible.has(id)) tracked.delete(id);
    if (Object.keys(values.value).some(id => !visible.has(Number(id)))) {
      const kept: typeof values.value = {};
      for (const id of visible) if (id in values.value) kept[id] = values.value[id];
      values.value = kept;
    }

    const changed = ids.value.filter(id => tracked.get(id)?.stamp !== stamp(id));
    if (!changed.length) return;
    const request = ++batch;
    for (const id of changed) tracked.set(id, { stamp: stamp(id), batch: request });
    let result: typeof values.value | undefined;
    try {
      result = await load(changed);
    } catch { /* 下次列表变化时重试这一批。 */ }
    const next = { ...values.value };
    for (const id of changed) {
      if (tracked.get(id)?.batch !== request) continue;
      if (!result) tracked.delete(id);
      if (result && id in result) next[id] = result[id];
      else delete next[id];
    }
    values.value = next;
  }, { immediate: true });
  return values;
}
