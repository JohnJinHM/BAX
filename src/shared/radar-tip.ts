import { tr } from "../i18n/vue";

/** The engine returns ascending per-player means. Equal means are not surpassed. */
export function surpassedPercent(sorted: readonly number[] | undefined, value: number | null, lowerIsBetter = false) {
  if (value == null || !Number.isFinite(value) || !sorted?.length) return null;
  let left = 0, right = sorted.length;
  // The UI and the archive can accumulate the same mean in a different order.
  const eps = 1e-10 * Math.max(1, Math.abs(value));
  while (left < right) {
    const mid = Math.floor((left + right) / 2);
    if (lowerIsBetter ? sorted[mid] <= value + eps : sorted[mid] < value - eps) left = mid + 1;
    else right = mid;
  }
  return Math.round(100 * (lowerIsBetter ? sorted.length - left : left) / sorted.length);
}

export function radarDetail(percent: number | null, mean: string, reference: string, low: string, high: string, rule: string) {
  const rank = percent == null ? tr("暂无可比较的样本") : tr("超过了 {0}% 的玩家（本机归档）", percent);
  return [rank, "", tr("场均 {0} · 基准 {1}", mean, reference), tr("低值 {0} · 高值 {1}", low, high), "",
    tr("计算方式：{0}", rule)].join("\n");
}

/** One archive-wide read for both charts; retain only the latest archive revision. */
export function distributionCache<T>(read: () => Promise<T>) {
  let entry: { revision: string; data: Promise<T> } | undefined;
  return (revision: string) => {
    if (entry?.revision === revision) return entry.data;
    const data = read().catch(error => {
      if (entry?.data === data) entry = undefined;
      throw error;
    });
    entry = { revision, data };
    return data;
  };
}
