<script lang="ts">
import { commands, type RadarDistributions } from "./engine";
import { distributionCache, radarDetail, surpassedPercent } from "./radar-tip";
const readSamples = distributionCache(commands.radarDistributions);
</script>
<script setup lang="ts">
import { locale, tr } from "../i18n/vue";
import { computed, ref, shallowRef, useId, watch } from "vue";
import HoverTip from "./HoverTip.vue";

import { useRadarBaselines } from "./settings";
import { useSnapshot } from "./engine";
import { axisRatio, calibratedAxes, referenceValue, type RadarAxis } from "./player-analysis";

const props = defineProps<{title:string; axes:RadarAxis[]; values:(number|null)[]; games:number; destructionGames?:number; lossGames?:number; efficiencyGames?:number; compact?:boolean; readOnly?:boolean; team?:boolean}>();
const passive = computed(() => props.compact || props.readOnly);
const averageLabel = computed(() => props.team ? tr("队员场均") : tr("玩家场均"));
const chartDescription = computed(() => props.team ? tr("，实线为队员场均，虚线为参考基准") : tr("，实线为玩家场均，虚线为参考基准"));
const hatchId = useId();
const snapshot = useSnapshot();
const baselines = useRadarBaselines(snapshot);
const tipOpen = ref(false);
const samples = shallowRef<RadarDistributions>();
const revision = computed(() => {
  const a = snapshot.value?.archive;
  return [a?.reportSeq, a?.contextSeq, a?.resetSeq].join(":");
});
watch([tipOpen, revision], async ([open, rev], _, cleanup) => {
  if (!open || passive.value || props.team) return;
  let current = true;
  cleanup(() => { current = false; });
  try {
    const next = await readSamples(rev);
    if (current) samples.value = next;
  } catch {
    if (current) samples.value = undefined;
  }
});
const axes = computed(() => calibratedAxes(props.axes, baselines.value));
const ratios = computed(() => props.values.map((value,i) =>
  value == null || !props.games ? null : axisRatio(axes.value[i],value)));
const max = computed(() => Math.max(1,...ratios.value.map(n => n ?? 0)));
const position = (i:number, r:number) => {
  const a = 2*Math.PI*i/props.axes.length;
  return {x:150+Math.sin(a)*r, y:106-Math.cos(a)*r};
};
const ring = (radii:number[]) => radii.map((r,i) => {
  const p=position(i,r); return p.x+","+p.y;
}).join(" ");
const grid = (r:number) => ring(props.axes.map(() => r));
const points = computed(() => ratios.value.map((n,i) => n == null ? null : position(i,68*(n/max.value))));
const complete = computed(() => points.value.every(p => p != null));
const shape = computed(() => points.value.flatMap(p => p ? [p.x+","+p.y] : []).join(" "));
const format = (v:number) => v.toLocaleString(locale.value,{maximumFractionDigits:1});
function displayValue(i:number, compact = false) {
  const value = props.values[i];
  if (!props.games || value == null) return "–";
  const { key, unit } = axes.value[i];
  if (compact && locale.value === "en" && key === "objectives") return format(value);
  if (compact && key === "efficiency") return format(value)+tr("/分钟");
  return format(value)+(unit === "%" ? "" : " ")+unit;
}
const benchmark = computed(() => ring(axes.value.map(axis => 68 * axisRatio(axis, referenceValue(axis)) / max.value)));
const combatHints: Record<string,string> = {
  get destructionPer45() { return tr("只取至少 15 分钟的排位。每场用官方击毁分（摧毁敌方单位的价值）除以实际分钟数，再乘以 45，各场取等权平均。"); },
  get objectives() { return tr("每场战报记录的占点次数。"); },
  get lossPer45() { return tr("只取至少 15 分钟的排位。每场用官方损失分除以实际分钟数，再乘以 45，各场取等权平均。损失越少，点越靠外。"); },
  get efficiency() { return tr("每场的官方累计出兵分（含回收架次）除以整场分钟数，再对有效对局取平均。"); },
};
const tips = computed(() => [
  ...axes.value.map((axis,i) => {
    const rule = combatHints[axis.key] ?? tr("仅统计出兵价值可核对的排位对局。每场用{0}的累计出兵价值（含回收架次）除以八类作战单位的出兵价值总和，再取场均。", axis.label);
    const reference = referenceValue(axis).toLocaleString(locale.value, { maximumFractionDigits: 3 });
    const withUnit = (n: string) => n + " " + axis.unit;
    const count = axis.key === "destructionPer45" ? props.destructionGames : axis.key === "lossPer45" ? props.lossGames : axis.key === "efficiency" ? props.efficiencyGames : props.team ? props.games : undefined;
    const sample = count == null ? "" : props.team ? tr("有效样本 {0} 人场。", count) : tr("有效对局 {0} 场。", count);
    const percent = surpassedPercent(samples.value?.[axis.key]?.values, props.games ? props.values[i] : null, axis.lowerIsBetter);
    return {key:axis.key,title:axis.label,detail:radarDetail(percent, displayValue(i), withUnit(reference),
      withUnit(format(axis.low)), withUnit(format(axis.base)), rule + (sample ? " " + sample : ""))};
  }),
  {key:"average",title:averageLabel.value,detail:props.team ? tr("先算每名队员的历史排位场均，再对有有效样本的队员等权平均。") : tr("实线表示玩家在有效归档对局中的场均值。轴旁标注实际数值。")},
  {key:"baseline",title:tr("参考基准"),detail:tr("虚线连接各轴参考值，默认取玩家场均的 P50。参考值对应一半半径，两侧分别按低值与高值缩放。表现超出外圈时全图等比扩展。")},
]);
</script>
<template>
  <section class="radar" :class="{compact, passive}" :aria-label="title">
    <header v-if="!compact"><h4>{{ title }}</h4><small>{{ team ? tr("有效样本 · {0} 人场", games) : tr("多人对战 · {0} 场", games) }}</small></header>
    <HoverTip v-slot="{ trigger }" :items="tips" @visibility="tipOpen = $event">
    <svg :viewBox="locale === 'en' ? '-12 0 324 218' : compact ? '14 6 272 200' : '0 0 300 218'" role="group" :aria-label="title + chartDescription">
      <g v-if="!passive" class="dial" aria-hidden="true">
        <defs>
          <radialGradient :id="hatchId + '-heat'" gradientUnits="userSpaceOnUse" cx="150" cy="106" r="68">
            <stop stop-color="#480976" />
            <stop offset=".26" stop-color="#bd0094" />
            <stop offset=".47" stop-color="#fa1953" />
            <stop offset=".72" stop-color="#ff801a" />
            <stop offset="1" stop-color="#fff477" />
          </radialGradient>
          <pattern :id="hatchId" patternUnits="userSpaceOnUse" width="4" height="4" patternTransform="rotate(34)">
            <path d="M0 0V4" stroke="var(--signal)" opacity=".31" />
          </pattern>
        </defs>
        <polygon v-for="r in [17,51]" :key="r" :points="grid(r)" class="grid" />
        <!-- pathLength 用一圈的格数作单位，同心虚线圈叠成长短刻度。 -->
        <g class="ticks">
          <circle cx="150" cy="106" r="70" stroke-width=".6" opacity=".55" />
          <circle cx="150" cy="106" r="71" pathLength="120" stroke-width="2" stroke-dasharray=".16 .84" />
          <circle cx="150" cy="106" r="72" pathLength="24" stroke-width="4" stroke-dasharray=".04 .96" />
          <circle cx="150" cy="106" r="73" pathLength="12" stroke-width="6" stroke-dasharray=".02 .98" />
        </g>
      </g>
      <polygon v-for="fraction in [0.5,1]" :key="fraction" :points="grid(68*fraction)" class="grid" />
      <line v-for="(axis,i) in axes" :key="axis.label" x1="150" y1="106" :x2="position(i,68).x" :y2="position(i,68).y" class="grid" />
      <polygon v-if="!passive && games && complete" class="heat" :points="shape" :fill="`url(#${hatchId}-heat)`" />
      <polygon :points="benchmark" class="benchmark" />
      <polygon v-if="games && complete" :points="shape" class="data" />
      <polyline v-else-if="games" :points="shape" class="data partial" />
      <g v-if="!passive" class="dial" aria-hidden="true">
        <polygon v-if="games && complete" :points="shape" :fill="`url(#${hatchId})`" />
        <path d="M146 106h8M150 102v8" stroke="var(--bax-fg)" stroke-width=".85" />
      </g>
      <g v-for="(axis,i) in axes" :key="axis.label" class="axis-tip" role="img" :aria-label="tips[i].title+tr('，')+tips[i].detail" v-bind="passive ? {} : trigger(axis.key)">
        <circle v-if="points[i]" :cx="points[i]!.x" :cy="points[i]!.y" r="2.5" />
        <rect v-if="!passive && points[i]" class="dial" :x="points[i]!.x-2" :y="points[i]!.y-2" width="4" height="4" />
        <text :class="{ 'efficiency-label': axis.key === 'efficiency', north: i === 0, south: i === axes.length / 2 }" :x="position(i,84).x" :y="position(i,85).y-2" :text-anchor="Math.abs(position(i,1).x-150)<0.1 ? 'middle' : position(i,1).x>150 ? 'start' : 'end'">
          {{ axis.label }}<tspan :x="position(i,84).x" dy="14">{{ displayValue(i, true) }}</tspan>
        </text>
      </g>
    </svg>
    <span class="legend"><span v-bind="passive ? {} : trigger('average')"><i />{{ averageLabel }}</span><span v-bind="passive ? {} : trigger('baseline')"><i class="base" />{{ tr("参考基准") }}</span></span>
    </HoverTip>
  </section>
</template>
<style scoped>
.radar {min-width:0;font-variant-numeric:tabular-nums;}header {display:flex;align-items:baseline;gap:8px;}
h4 {margin:0;font-size:calc(14px * var(--bax-font-scale));}small,.legend {color:var(--bax-muted);font-size:calc(12px * var(--bax-font-scale));}
svg {display:block;width:100%;max-height:224px;}.grid {stroke:var(--bax-border);fill:none;}.benchmark {fill:none;stroke:var(--bax-muted);stroke-dasharray:4 3;stroke-width:1.6;}
.data {fill:color-mix(in srgb,var(--bax-data) 16%,transparent);stroke:var(--bax-data);stroke-width:2;}.partial {fill:none;}circle {fill:var(--bax-data);}
text {fill:var(--bax-fg);font-size:calc(12px * var(--bax-font-scale));}tspan {fill:var(--bax-muted);font-size:calc(11px * var(--bax-font-scale));}
/* 效率轴标签右对齐于 x=66，长数值向内移，给图表左边留出 2px。 */
.efficiency-label {transform-box:fill-box;transform:translateX(max(0px, calc(100% - 64px)));}
.legend {display:flex;align-items:center;justify-content:center;gap:6px;}.legend i {width:15px;border-top:2px solid var(--bax-data);}.legend .base {margin-left:6px;border-top:2px dashed var(--bax-muted);}
.axis-tip,.legend span {cursor:help;}
.axis-tip text {pointer-events:bounding-box;}
.legend span {display:inline-flex;gap:5px;align-items:center;}
.legend span:focus-visible,.axis-tip:focus-visible {outline:1px solid var(--bax-accent);}
.compact {--bax-data:var(--bax-unit-preference); margin:4px 0 8px;}
.compact svg {max-height:min(205px, calc(var(--tip-room, 400px) - 120px));}
.compact .legend {display:flex;justify-content:center;}
.passive .axis-tip,.passive .legend span {cursor:inherit;}
.radar:lang(en) header { display: grid; gap: 1px; }
.radar:lang(en) header small { white-space: nowrap; }
.radar:lang(en) .legend { flex-wrap: wrap; }

.dial, .heat { display: none; }
@container style(--bax-radar-layout: framed) {
  .radar:not(.passive) header { justify-content: center; flex-wrap: wrap; text-align: center; }
  .radar:not(.passive) svg { margin-block: 6px; max-height: 244px; }
  .radar:not(.passive) .grid { stroke: var(--bax-divider); }
  .radar:not(.passive) .benchmark { stroke-width: 1.2; }
  .radar:not(.passive) .axis-tip circle { fill: transparent; }
  .radar:not(.passive) rect.dial { display: inline; fill: var(--bax-data); }
  .radar:not(.passive) text { fill: var(--bax-muted); }
  .radar:not(.passive) .north { transform: translateY(-5px); }
  .radar:not(.passive) .south { transform: translateY(5px); }
  .radar:not(.passive) tspan { fill: var(--bax-fg); font: 700 12px var(--bax-mono); }
  .radar:not(.passive) .efficiency-label tspan { font-size: 10.5px; }
  .radar:not(.passive) .legend { flex-wrap: wrap; }
}
@container style(--bax-radar-layout: instrument) {
  .radar:not(.passive) {
    --signal: var(--bax-radar-combat);
    --beam: var(--bax-accent);
    --bax-data: var(--signal);
    padding-bottom: calc(11px * var(--bax-density));
    background: radial-gradient(ellipse at center, color-mix(in srgb, var(--beam) 10%, transparent), transparent 68%);
  }
  .radar.preference:not(.passive) { --signal: var(--bax-radar-preference); --beam: var(--bax-info); }
  .radar:not(.passive) header { justify-content: space-between; padding: 10px 4% 1px; gap: 3px; }
  .radar:not(.passive) h4 { display: flex; gap: 7px; align-items: center; color: var(--bax-nav-fg); }
  .radar:not(.passive) h4::before {
    content: "";
    width: 5px;
    height: 5px;
    background: var(--signal);
    box-shadow: 0 0 6px var(--beam);
  }
  .radar:not(.passive) svg { height: clamp(216px, 42cqi, 264px); max-height: none; }
  .dial { display: inline; pointer-events: none; }
  .ticks circle { stroke: var(--bax-muted); fill: none; opacity: .55; }
  .radar:not(.passive) .grid { stroke: var(--bax-muted); stroke-opacity: .35; stroke-width: .65; }
  .radar:not(.passive) .benchmark { stroke: var(--bax-fg); stroke-width: 1.2; stroke-opacity: .85; }
  .radar:not(.passive) .data { stroke-width: 1.5; filter: drop-shadow(0 0 3px var(--beam)); }
  .radar:not(.passive) .data:not(.partial) { fill: color-mix(in srgb, var(--beam) 22%, transparent); }
  .radar:not(.passive) .axis-tip circle { fill: transparent; }
  .radar:not(.passive) .north { transform: translateY(-6px); }
  .radar:not(.passive) .south { transform: translateY(6px); }
  rect.dial { fill: var(--bax-value); filter: drop-shadow(0 0 3px var(--beam)); }
  .radar:not(.passive) text { font-size: min(13px, calc(12px * var(--bax-font-scale))); }
  .radar:not(.passive) tspan {
    font: 600 min(13px, calc(12.5px * var(--bax-font-scale))) var(--bax-mono);
    fill: var(--signal);
  }
  .radar:not(.passive) .efficiency-label tspan { font-size: 11px; }
  .radar:not(.passive) :is(small, .legend) { font-size: calc(11px * var(--bax-font-scale)); }
  .radar:not(.passive) .legend { gap: 10px; }
  .radar:not(.passive) .legend .base { border-width: 1px; }
}
@container style(--bax-panel-finish: ironbow) {
  .radar:not(.passive) { background: none; }
  .radar:not(.passive) h4::before {
    width: 3px;
    height: 13px;
    transform: skew(-22deg);
    background: var(--bax-accent);
    box-shadow: 5px 0 var(--bax-accent);
    margin-right: 5px;
  }
  .radar:not(.passive) .data { stroke: #fff5b9; filter: drop-shadow(0 0 4px #ff5324); }
  .heat { display: inline; fill-opacity: .92; pointer-events: none; }
  .radar:not(.passive) .data:not(.partial) { fill: none; }
  .dial polygon[fill] { display: none; }
  .radar:not(.passive) .axis-tip circle { fill: white; filter: drop-shadow(0 0 3px #ff732a); }
  rect.dial { display: none; }
}
</style>
