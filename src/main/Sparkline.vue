<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { locale, tr } from "../i18n/vue";
import { rating } from "../shared/format";

const props = defineProps<{
  points: { at: number; value: number }[];
  width?: number;
  height?: number;
}>();

const width = computed(() => props.width ?? 560);
const height = computed(() => props.height ?? 96);
const pad = 6;

const shape = computed(() => {
  const pts = props.points;
  if (pts.length < 2) return null;
  const xs = pts.map((p) => p.at);
  const ys = pts.map((p) => p.value);
  const [x0, x1] = [Math.min(...xs), Math.max(...xs)];
  const [y0, y1] = [Math.min(...ys), Math.max(...ys)];
  const sx = (x: number) => pad + ((x - x0) / Math.max(1, x1 - x0)) * (width.value - pad * 2);
  const sy = (y: number) => y1 === y0 ? height.value / 2 : height.value - pad - ((y - y0) / (y1 - y0)) * (height.value - pad * 2);
  const nodes = pts.map(p => ({ ...p, x: sx(p.at), y: sy(p.value) }));
  const line = nodes.map(p => `${p.x.toFixed(1)},${p.y.toFixed(1)}`).join(" ");
  return { nodes, line, min: y0, max: y1 };
});

const preview = ref<number | null>(null);
const last = computed(() => props.points.length - 1);
const index = computed(() => preview.value ?? last.value);
const point = computed(() => shape.value?.nodes[index.value]);
const date = computed(() => point.value && new Date(point.value.at).toLocaleString(locale.value, {
  year: "numeric", month: "2-digit", day: "2-digit", hour: "2-digit", minute: "2-digit", hour12: false,
}));
watch(() => props.points, () => { preview.value = null; });

function inspect(event: PointerEvent) {
  const nodes = shape.value?.nodes;
  if (!nodes) return;
  const rect = (event.currentTarget as SVGSVGElement).getBoundingClientRect();
  const x = (event.clientX - rect.left) * width.value / rect.width;
  // 记录按时间升序，采样间隔不固定。取横坐标最近的节点。
  let lo = 0, hi = nodes.length - 1;
  while (lo < hi) {
    const mid = (lo + hi) >> 1;
    if (x < (nodes[mid].x + nodes[mid + 1].x) / 2) hi = mid;
    else lo = mid + 1;
  }
  preview.value = lo;
}

function navigate(event: KeyboardEvent) {
  switch (event.key) {
    case "ArrowLeft": case "ArrowDown": preview.value = Math.max(0, index.value - 1); break;
    case "ArrowRight": case "ArrowUp": preview.value = Math.min(last.value, index.value + 1); break;
    case "Home": preview.value = 0; break;
    case "End": preview.value = last.value; break;
    case "Escape": preview.value = null; break;
    default: return;
  }
  event.preventDefault();
}
</script>

<template>
  <div class="spark" :style="{ maxWidth: width + 'px' }">
    <template v-if="shape && point">
      <svg :viewBox="`0 0 ${width} ${height}`" :width="width" :height="height"
        role="slider" tabindex="0" :aria-label="tr('ELO 变化')" :aria-valuemin="1" :aria-valuemax="points.length"
        :aria-valuenow="index + 1" :aria-valuetext="`${date} · ELO ${rating(point.value)}`"
        @pointerdown="inspect" @pointermove="inspect" @pointerleave="preview = null"
        @focus="preview ??= last" @blur="preview = null" @keydown="navigate">
        <line v-if="preview != null" :x1="point.x" :x2="point.x" y1="0" :y2="height" stroke="var(--bax-muted)" stroke-dasharray="4 3" />
        <polyline :points="shape.line" fill="none" stroke="var(--bax-data)" stroke-width="2" stroke-linejoin="round" />
        <circle :cx="point.x" :cy="point.y" :r="preview == null ? 3.5 : 5" fill="var(--bax-data)" stroke="var(--bax-surface)" />
      </svg>
      <div class="range num">
        <template v-if="preview != null"><strong>ELO {{ rating(point.value) }}</strong> · {{ date }}</template>
        <template v-else>{{ tr("最低 {0} · 最高 {1}", Math.round(shape.min), Math.round(shape.max)) }}</template>
      </div>
    </template>
    <div v-else class="hint">{{ tr("记录少于两次，还画不出变化。") }}</div>
  </div>
</template>

<style scoped>
svg {
  display: block;
  max-width: 100%;
  height: auto;
  cursor: crosshair;
  touch-action: pan-y;
}
svg:focus-visible { outline: 1px solid var(--bax-accent); outline-offset: 2px; }
.range strong { color: var(--bax-data); }

.range {
  margin-top: 4px;
  font-size: calc(12px * var(--bax-font-scale));
  color: var(--bax-muted);
}
</style>
