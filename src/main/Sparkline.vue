<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { locale, tr } from "../i18n/vue";
import type { MatchRating } from "../shared/bindings/MatchRating";
import type { RatingPoint } from "../shared/bindings/RatingPoint";

const props = defineProps<{ matches: MatchRating[]; history: RatingPoint[] }>();
const daily = ref(false);
const recent = ref(false);
const preview = ref<number>();
const root = ref<HTMLElement>();
const width = ref(480);
const observer = new ResizeObserver(([entry]) => { width.value = Math.max(160, entry.contentRect.width); });
onMounted(() => observer.observe(root.value!));
onBeforeUnmount(() => observer.disconnect());

const matches = computed(() => recent.value ? props.matches.slice(-20) : props.matches);
const points = computed(() => {
  if (!daily.value) return matches.value;
  const start = recent.value ? matches.value[0]?.at : 0;
  if (start == null) return [];
  const result: MatchRating[] = [];
  let day = "";
  for (const { at, rating } of props.history) {
    if (at < start || rating == null) continue;
    const next = new Date(at).toDateString();
    if (next === day) result.pop();
    result.push({ matchId: 0, at, before: result.at(-1)?.after ?? null, after: rating });
    day = next;
  }
  return result;
});
watch(points, () => { preview.value = undefined; });
const last = computed(() => points.value.length - 1);
const index = computed(() => preview.value ?? last.value);
const missing = computed(() => matches.value.filter(p => p.before == null || p.after == null).length);
const number = (n: number | null) => n == null ? "—" : n.toLocaleString(locale.value, { maximumFractionDigits: 2 });
const change = (p: Pick<MatchRating, "before" | "after">) =>
  p.after == null || p.before == null ? null : p.after - p.before;
const signed = (n: number | null) => (n != null && n > 0 ? "+" : "") + number(n);
const tone = (n: number | null) => n == null || n === 0 ? "flat" : n > 0 ? "gain" : "loss";
const date = (at: number | null) => at == null ? tr("时间未知") : new Date(at).toLocaleString(locale.value,
  daily.value ? { dateStyle: "medium" } : { dateStyle: "medium", timeStyle: "short" });

const chart = computed(() => {
  const data = points.value;
  let low = Infinity;
  let high = -Infinity;
  for (const point of data) {
    for (const value of [point.before, point.after]) {
      if (value == null) continue;
      low = Math.min(low, value);
      high = Math.max(high, value);
    }
  }
  if (!Number.isFinite(low)) return null;
  const before = daily.value ? data[0].after : data[0].before;
  const after = data[data.length - 1].after;
  const delta = change({ before, after });
  const step = Math.max(1, Math.ceil((high - low) / 4));
  const top = Math.floor((high + low) / 2 + 2 * step);
  const y = (value: number) => 14 + (top - value) * 39 / step;
  const ticks = Array.from({ length: 5 }, (_, i) => top - i * step);
  const span = width.value - 76;
  const offset = !daily.value && before != null ? 1 : 0;
  const intervals = data.length - 1 + offset;
  const x = (i: number) => 48 + span * (intervals ? (i + offset) / intervals : 0.5);
  const nodes = data.map((p, i) => ({
    ...p, x: x(i), y: p.after == null ? null : y(p.after), delta: change(p),
  }));
  // Plot one score per boundary. Keep actual match deltas in the inspector.
  let path = "";
  let gaps = "";
  let previous = "";
  let skipped = false;
  if (offset && before != null) {
    previous = "48," + y(before);
    path = "M" + previous;
  }
  const dots = [];
  for (const node of nodes) {
    if (node.y == null) {
      skipped = true;
      continue;
    }
    const point = node.x + "," + node.y;
    if (skipped && previous) gaps += "M" + previous + "L" + point;
    path += (previous && !skipped ? "L" : "M") + point;
    if (span / intervals >= 14 || skipped || !previous) dots.push({ x: node.x, y: node.y });
    previous = point;
    skipped = false;
  }
  const count = Math.min(data.length, Math.max(2, Math.floor(span / 80)));
  const labels = Array.from({ length: count }, (_, i) => {
    const j = Math.round(i * (data.length - 1) / Math.max(1, count - 1));
    const at = data[j].at;
    return { x: x(j), text: daily.value && at != null
      ? new Date(at).toLocaleDateString(locale.value, { month: "numeric", day: "numeric" }) : "#" + (j + 1) };
  });
  return { before, after, delta, high, low, nodes, path, gaps, dots, offset, intervals, ticks, y, labels };
});
const active = computed(() => chart.value?.nodes[index.value]);
function inspect(event: PointerEvent) {
  const rect = (event.currentTarget as SVGSVGElement).getBoundingClientRect();
  const fraction = (event.clientX - rect.left - 48) / (width.value - 76);
  if (!chart.value) return;
  const i = Math.round(fraction * chart.value.intervals) - chart.value.offset;
  preview.value = Math.max(0, Math.min(last.value, i));
}
</script>

<template>
  <div ref="root" class="elo">
    <div class="controls">
      <div>
          <button :aria-pressed="!daily" @click="daily = false">{{ tr("按局") }}</button>
          <button :aria-pressed="daily" @click="daily = true">{{ tr("按天") }}</button>
      </div>
      <div>
          <button :aria-pressed="recent" @click="recent = true">{{ tr("最近 20 局") }}</button>
          <button :aria-pressed="!recent" @click="recent = false">{{ tr("全部") }}</button>
      </div>
    </div>
    <template v-if="chart && active">
      <div class="summary">
        <span>{{ tr("起始分") }}<b>{{ number(chart.before) }}</b></span>
        <span>{{ tr("最终分") }}<b>{{ number(chart.after) }}</b></span>
        <span>{{ tr("净变化") }}<b :class="tone(chart.delta)">{{ signed(chart.delta) }}</b></span>
        <span>{{ tr("最高分") }}<b>{{ number(chart.high) }}</b></span>
        <span>{{ tr("最低分") }}<b>{{ number(chart.low) }}</b></span>
      </div>
      <svg width="100%" height="200" role="slider" tabindex="0" :aria-label="tr('ELO 变化')"
        :aria-valuemin="1" :aria-valuemax="points.length" :aria-valuenow="index + 1"
        :aria-valuetext="date(active.at) + ' ' + number(active.after) + ' ' + signed(active.delta)"
        @pointermove="inspect" @pointerdown="inspect" @pointerleave="preview = undefined"
        @keydown.left.prevent="preview = Math.max(0, index - 1)" @keydown.right.prevent="preview = Math.min(last, index + 1)"
        @keydown.home.prevent="preview = 0" @keydown.end.prevent="preview = last">
        <g v-for="tick in chart.ticks" :key="tick">
          <line x1="48" :x2="width - 28" :y1="chart.y(tick)" :y2="chart.y(tick)" stroke="var(--bax-border)" />
          <text x="42" :y="chart.y(tick) + 4" text-anchor="end">{{ tick }}</text>
        </g>
        <text v-for="label in chart.labels" :key="label.x" :x="label.x" y="192" text-anchor="middle">{{ label.text }}</text>
        <path :d="chart.gaps" fill="none" stroke="var(--bax-muted)" stroke-dasharray="3 4" />
        <path :d="chart.path" fill="none" stroke="var(--bax-accent)" stroke-width="2" stroke-linejoin="round" stroke-linecap="round" />
        <circle v-for="dot in chart.dots" :key="dot.x" :cx="dot.x" :cy="dot.y" r="2.4" fill="var(--bax-accent)" />
        <line v-if="preview != null" :x1="active.x" :x2="active.x" y1="10" y2="174" stroke="var(--bax-muted)" stroke-dasharray="3 3" />
        <circle v-if="active.y != null" :cx="active.x" :cy="active.y" r="5" fill="var(--bax-accent)" stroke="var(--bax-surface)" stroke-width="2" />
      </svg>
      <div class="detail">
        <span v-if="!daily">{{ tr("第 {0} 局", index + 1) }} · #{{ active.matchId }}</span>
        <span>{{ date(active.at) }}</span>
        <b>{{ number(active.before) }} → {{ number(active.after) }}</b>
        <b :class="tone(active.delta)">{{ signed(active.delta) }}</b>
      </div>
    </template>
    <p v-else class="hint">{{ tr("暂无评分记录") }}</p>
    <small v-if="!daily && missing">{{ tr("{0} 局评分不完整", missing) }}</small>
    <small>{{ tr("按局使用本机排位战报，按天使用每日最后一次评分快照。") }}</small>
  </div>
</template>

<style scoped>
.elo { font-variant-numeric: tabular-nums; }
.controls, .summary, .detail { display:flex; flex-wrap:wrap; gap:8px 12px; align-items:center; margin-bottom:10px; }
.controls, .summary { justify-content:space-between; }
button { font-size: .85em; padding:4px 8px; }
button[aria-pressed=true] { color:var(--bax-on-accent); background:var(--bax-accent); }
.summary, small { color:var(--bax-muted); font-size:.84em; }
small, b { display:block; }
b { color:var(--bax-fg); font-size:1.12em; }
.gain { color:var(--bax-good); }
.loss { color:var(--bax-bad); }
.flat { color:var(--bax-soft); }
svg { cursor:crosshair; margin-bottom:8px; }
text { fill:var(--bax-soft); font-size:calc(11px * var(--bax-font-scale)); }
.detail { font-size:.9em; }
</style>
