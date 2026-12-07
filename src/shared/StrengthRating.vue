<script setup lang="ts">
import { locale, tr } from "../i18n/vue";
import { computed } from "vue";
import type { PlayStyle } from "./bindings/PlayStyle";
import type { StrengthRating } from "./bindings/StrengthRating";

/** `compact` 用在悬浮窗的名字行；`detailed` 用在玩家档案，把分数和依据直接写出来。 */
const props = defineProps<{ rating?: StrengthRating; compact?: boolean; detailed?: boolean; gradeOnly?: boolean }>();

const styleNames: Record<PlayStyle, string> = { get frontline() { return tr("前线型"); }, get mixed() { return tr("综合型"); }, get support() { return tr("支援型"); } };

const style = computed(() => props.rating?.style ? styleNames[props.rating.style] : null);
/** A、B、C 各一档；不及格的 D+ 与 D、D- 分开。 */
const tier = computed(() => {
  const grade = props.rating?.grade ?? "";
  if (grade.startsWith("A")) return 1;
  if (grade.startsWith("B")) return 2;
  if (grade.startsWith("C")) return 3;
  return grade === "D+" ? 4 : 5;
});
const basis = computed(() => {
  const rating = props.rating;
  if (!rating) return "";
  const reports = rating.matches - rating.summaries;
  return [
    reports ? tr("{0} 场完整战报", reports) : null,
    rating.summaries ? tr("{0} 场比赛摘要", rating.summaries) : null,
    rating.career ? tr("生涯数据") : null,
  ].filter(Boolean).join(" + ");
});
/** 场数不到二十场时等级不稳，标出来。 */
const thin = computed(() => (props.rating?.matches ?? 0) < 20);
const hint = computed(() => {
  const rating = props.rating;
  if (!rating) return "";
  return [
    tr("实力评级 {0} · {1} 分（40 及格，50 为活跃玩家中位）", rating.grade, rating.score.toFixed(1)),
    style.value ? tr("打法：{0}", style.value) : tr("打法：战报不足，暂不判定"),
    tr("依据：{0}", basis.value),
    thin.value ? tr("不到 20 场比赛，等级仅供参考") : null,
    rating.smurf ? tr("排位场数很少，但生涯数据达到老玩家前列，可能是小号") : null,
  ].filter(Boolean).join("\n");
});
</script>

<template>
  <span v-if="rating" class="strength-rating" :class="{ compact, detailed, thin }" :data-tier="tier" :aria-label="hint" :title="hint">
    <b class="grade">{{ rating.grade }}</b>
    <span v-if="detailed" class="score">{{ tr("{0} 分", rating.score.toFixed(1)) }}</span>
    <span v-if="style && !gradeOnly" class="style">{{ compact ? style[0] : detailed || locale === 'en' ? style : style.slice(0, 2) }}</span>
    <span v-if="rating.smurf && !gradeOnly" class="smurf">{{ compact ? tr("小") : tr("小号?") }}</span>
    <span v-if="detailed" class="basis">{{ basis }}</span>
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
.strength-rating.detailed { max-width: 100%; flex-wrap: wrap; gap: 0 .4em; margin-inline-start: 0; }
.detailed .basis { white-space: normal; overflow-wrap: anywhere; }
.strength-rating.thin { border-style: dashed; opacity: .75; }
.grade { font-weight: 700; font-variant-numeric: tabular-nums; }
.score { font-variant-numeric: tabular-nums; }
.basis { color: var(--bax-muted); font-size: .9em; }
.style { color: var(--bax-muted); font-size: .9em; }
.smurf { color: var(--bax-danger); font-size: .9em; }
.strength-rating[data-tier="1"] { color: var(--bax-tier-1); }
.strength-rating[data-tier="2"] { color: var(--bax-tier-2); }
.strength-rating[data-tier="3"] { color: var(--bax-tier-3); }
.strength-rating[data-tier="4"] { color: var(--bax-tier-4); }
.strength-rating[data-tier="5"] { color: var(--bax-tier-5); }
</style>
