<script setup lang="ts">
import { computed } from "vue";
import type { PlayStyle } from "./bindings/PlayStyle";
import type { StrengthRating } from "./bindings/StrengthRating";

const props = defineProps<{ rating?: StrengthRating; compact?: boolean }>();

const styleNames: Record<PlayStyle, string> = { frontline: "前线型", mixed: "综合型", support: "支援型" };

const style = computed(() => props.rating?.style ? styleNames[props.rating.style] : null);
/** A、B、C 各一档；不及格的 D+ 与 D、D- 分开。 */
const tier = computed(() => {
  const grade = props.rating?.grade ?? "";
  if (grade.startsWith("A")) return 1;
  if (grade.startsWith("B")) return 2;
  if (grade.startsWith("C")) return 3;
  return grade === "D+" ? 4 : 5;
});
const hint = computed(() => {
  const rating = props.rating;
  if (!rating) return "";
  const basis = [
    rating.matches ? `${rating.matches} 场排位战报` : null,
    rating.career ? "生涯数据" : null,
  ].filter(Boolean).join(" + ");
  return [
    `实力评级 ${rating.grade} · ${rating.score.toFixed(1)} 分（40 及格，50 为活跃玩家中位）`,
    style.value ? `打法：${style.value}` : "打法：战报不足，暂不判定",
    `依据：${basis}`,
    rating.smurf ? "排位场数很少，但生涯数据达到老玩家前列，可能是小号" : null,
  ].filter(Boolean).join("\n");
});
</script>

<template>
  <span v-if="rating" class="strength-rating" :class="{ compact }" :data-tier="tier" :aria-label="hint" :title="hint">
    <b class="grade">{{ rating.grade }}</b>
    <span v-if="style" class="style">{{ compact ? style[0] : style.slice(0, 2) }}</span>
    <span v-if="rating.smurf" class="smurf">{{ compact ? "小" : "小号?" }}</span>
  </span>
</template>

<style scoped>
.strength-rating {
  display: inline-flex;
  flex: none;
  align-items: baseline;
  gap: .3em;
  margin-inline-start: .4em;
  padding: 0 .4em;
  border: 1px solid var(--bax-border);
  border-radius: var(--bax-radius-xs);
  color: var(--bax-accent-text);
  font-size: .85em;
  white-space: nowrap;
}
.strength-rating.compact { gap: 1px; margin-inline-start: 0; padding-inline: 2px; line-height: 1.25; }
.grade { font-weight: 700; font-variant-numeric: tabular-nums; }
.style { color: var(--bax-muted); font-size: .9em; }
.smurf { color: var(--bax-danger); font-size: .9em; }
.strength-rating[data-tier="1"] { color: var(--bax-tier-1); }
.strength-rating[data-tier="2"] { color: var(--bax-tier-2); }
.strength-rating[data-tier="3"] { color: var(--bax-tier-3); }
.strength-rating[data-tier="4"] { color: var(--bax-tier-4); }
.strength-rating[data-tier="5"] { color: var(--bax-tier-5); }
</style>
