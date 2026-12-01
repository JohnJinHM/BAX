import { ref, watch } from "vue";
import { commands, useSnapshot } from "./engine";

function rating(score: number): string {
  const rounded = Math.round(score);
  if (rounded <= 2) return "神";
  if (rounded <= 4) return "大腿";
  if (rounded <= 6) return "平均";
  if (rounded <= 8) return "小蛆";
  return "大蛆";
}

export function useMaggotRatings(playerIds: () => number[]) {
  const snapshot = useSnapshot();
  const ratings = ref<Partial<Record<number, string>>>({});
  watch([
    () => [...new Set(playerIds())].sort((a, b) => a - b).join(","),
    () => snapshot.value?.archive.seq,
  ], async ([ids], _, onCleanup) => {
    let stale = false;
    onCleanup(() => { stale = true; });
    if (!ids) {
      ratings.value = {};
      return;
    }
    try {
      const scores = await commands.maggotScores(ids.split(",").map(Number));
      if (!stale) {
        ratings.value = Object.fromEntries(
          Object.entries(scores).flatMap(([id, score]) =>
            score == null ? [] : [[id, `${score.toFixed(1)} ${rating(score)}`] as const],
          ),
        );
      }
    } catch {
      if (!stale) ratings.value = {};
    }
  }, { immediate: true });
  return ratings;
}
