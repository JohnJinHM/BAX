<script setup lang="ts">
import { computed, ref } from "vue";
import type { EChartsCoreOption } from "echarts/core";
import type { Team } from "../shared/bindings/Team";
import EChart from "./EChart.vue";
import HoverTip from "../shared/HoverTip.vue";
import { axisCommon, colors, escapeChartText, tooltipCommon } from "./report-chart";
import { returnLine, scoreLogTicks, type ScorePoint, type unitScatter } from "./unit-scatter";

const props = defineProps<{
  data: ReturnType<typeof unitScatter>; loading: boolean;
  teamLabel: (team: Team) => string; teamColor: (team: Team | null) => string;
}>();
const expanded = ref(false);
const logarithmic = ref(true);
const number = new Intl.NumberFormat("zh-CN", { maximumFractionDigits: 1 });
const coefficient = new Intl.NumberFormat("zh-CN", { maximumSignificantDigits: 5 });
const percent = new Intl.NumberFormat("zh-CN", { style: "percent", maximumFractionDigits: 1 });
const rateTip = computed(() => {
  const { returnRate, totalScore, totalCost } = props.data;
  if (returnRate == null) return "所选单位的总价值为 0，无法计算平均回报率。";
  return `原始分值斜率 k = ${coefficient.format(returnRate)}\n总摧毁 ${number.format(totalScore)} 分 ÷ 总价值 ${number.format(totalCost)} 分\n每投入 100 分，平均摧毁 ${number.format(100 * returnRate)} 分。`;
});
const teams = computed(() => {
  const present = new Set(props.data.points.map(p => p.team));
  return (["alpha", "bravo", "spectators", null, "mixed"] as const).filter(team => present.has(team));
});
const label = (team: ScorePoint["team"]) => team === "mixed" ? "多队重合" : team ? props.teamLabel(team) : "队伍未知";
const color = (team: ScorePoint["team"]) => team === "mixed" ? colors.value.fg : props.teamColor(team);
const symbol = (team: ScorePoint["team"]) => team === "mixed" ? "diamond" : team === "bravo" ? "rect" : "circle";
const option = computed<EChartsCoreOption>(() => {
  const c = colors.value;
  const log = logarithmic.value;
  const offset = log ? 1 : 0;
  const maxCost = props.data.points.reduce((max, p) => Math.max(max, p.cost), 0);
  const maxScore = props.data.points[0]?.score ?? 0;
  function axis(max: number) {
    const base = { ...axisCommon.value, axisLine: { show: true, lineStyle: { color: c.faint } } };
    if (!log) return { ...base, type: "value", min: 0, max: max > 0 ? undefined : 1, minInterval: 1, splitNumber: 5 };
    const values = scoreLogTicks(max).map(v => v + 1);
    return { ...base, type: "log", logBase: 10, min: 1, max: values[values.length - 1],
      axisTick: { ...base.axisTick, customValues: values },
      axisLabel: { ...base.axisLabel, customValues: values, hideOverlap: true, formatter: (v: number) => number.format(v - 1) } };
  }
  const rate = props.data.returnRate;
  // End the reference at the observed price or score boundary, whichever is reached first.
  const end = rate != null && rate > 0 ? Math.min(maxCost, maxScore / rate) : maxCost;
  return {
    animation: false,
    grid: { left: 12, right: 22, top: 26, bottom: 46, containLabel: true },
    xAxis: { ...axis(maxCost), name: "单位价值（分）", nameLocation: "middle", nameGap: 28,
      nameTextStyle: { color: c.muted } },
    yAxis: axis(maxScore),
    tooltip: { ...tooltipCommon.value, trigger: "item", formatter: ({seriesId, dataIndex}: {seriesId:string; dataIndex:number}) => {
      if (seriesId === "average-return") return "平均回报率<br>" + rateTip.value.replaceAll("\n", "<br>");
      const point = props.data.points[dataIndex];
      if (!point) return "";
      const list = [...point.units.values()].slice(0, 8).map(u =>
        escapeChartText(u.name) + " · " + escapeChartText(u.player) + (u.count > 1 ? " ×" + u.count : ""));
      if (point.units.size > list.length) list.push("其余见图下的单位明细");
      return ["价值 " + number.format(point.cost) + " 分　摧毁 " + number.format(point.score) + " 分",
        label(point.team) + " · " + point.count + " 次出兵", ...list].join("<br>");
    }},
    series: [{ id: "average-return", name: "平均回报率", type: "lines", coordinateSystem: "cartesian2d", polyline: true,
      lineStyle: { color: c.fg, type: "dashed", width: 2, opacity: 0.85 }, emphasis: { lineStyle: { width: 3, opacity: 1 } },
      data: rate == null ? [] : [{ coords: returnLine(rate, end, log) }] },
    { type: "scatter", z: 3, clip: false, data: props.data.points.map(p => ({
      value: [p.cost + offset, p.score + offset], symbol: symbol(p.team), symbolSize: Math.min(22, 8 + Math.log2(p.count) * 2.6),
      itemStyle: { color: color(p.team), opacity: 0.78, borderColor: c.surface, borderWidth: 1 },
    })) }],
  };
});
</script>
<template>
  <section class="scatter" aria-label="单位价值与摧毁分散点图">
    <header>
      <h4>单位价值与摧毁分</h4>
      <div class="scale" role="group" aria-label="散点图坐标轴">
        <button type="button" :aria-pressed="!logarithmic" @click="logarithmic = false">线性轴</button>
        <button type="button" :aria-pressed="logarithmic" @click="logarithmic = true">对数轴</button>
      </div>
    </header>
    <p v-if="data.plotted" class="coverage">{{ data.plotted }} 次出兵 · 单次平均摧毁 {{ number.format(data.average!) }} 分<span v-if="data.eligible > data.plotted"> · 另有 {{ data.eligible - data.plotted }} 次缺少可核对的价格或摧毁明细</span> · 点越大，重合次数越多。<span v-if="logarithmic">双轴按 log₁₀(1 + 分值) 显示。</span></p>
    <template v-if="data.plotted">
      <div class="plot-head"><span>摧毁分数（分）</span><span class="keys"><span v-for="team in teams" :key="String(team)"><i :class="symbol(team)" :style="{background:color(team)}" />{{ label(team) }}</span>
        <HoverTip v-slot="{trigger}" :items="[{key:'rate', title:'平均回报率', detail:rateTip}]">
          <span v-bind="trigger('rate')" class="mean"><i v-if="data.returnRate != null" />平均回报率 {{ data.returnRate == null ? '–' : percent.format(data.returnRate) }}</span>
        </HoverTip>
      </span></div>
      <EChart :option="option" :height="320" :label="`单位价值与摧毁分，${logarithmic ? '对数轴' : '线性轴'}。\n${rateTip} 单位明细见下表。`" />
      <details @toggle="expanded = ($event.target as HTMLDetailsElement).open"><summary>单位明细</summary>
        <div v-if="expanded" class="table-wrap"><table>
          <thead><tr><th>单位</th><th>出兵玩家</th><th>单位价值</th><th>摧毁分</th><th>次数</th></tr></thead>
          <tbody v-for="p in data.points" :key="p.cost+'/'+p.score"><tr v-for="[key, u] in p.units" :key="key">
            <td>{{ u.name }}</td><td>{{ u.player }}</td><td>{{ p.cost }}</td><td>{{ p.score }}</td><td>{{ u.count }}</td>
          </tr></tbody>
        </table></div>
      </details>
    </template>
    <p v-else class="empty" role="status">{{ !data.eligible ? "没有符合筛选的单位。" : loading ? "正在读取战报摧毁明细…" : "缺少可核对的单位价值或战报摧毁明细。" }}</p>
  </section>
</template>
<style scoped>
.scatter { margin:16px 0; font-variant-numeric:tabular-nums; }
header,.plot-head,.keys,.keys span,.mean { display:flex; align-items:center; gap:8px; }
header,.plot-head { justify-content:space-between; flex-wrap:wrap; }
h4 { margin:0; color:var(--bax-fg); }
.coverage,.keys,.mean,.plot-head,.empty { color:var(--bax-soft); font-size:calc(12px * var(--bax-font-scale)); }
.coverage { margin:6px 0 18px; }
.scale { display:inline-flex; gap:2px; }
.scale button { padding:3px 9px; font-size:calc(12px * var(--bax-font-scale)); }
.scale button[aria-pressed=true] { border-color:var(--bax-accent); color:var(--bax-fg); background:var(--bax-selected-bg); }
.keys .mean { color:var(--bax-fg); cursor:help; }.keys .mean i { width:19px; height:0; border-top:2px dashed var(--bax-fg); }
.keys { flex-wrap:wrap; gap:12px; }.keys span { gap:5px; }.keys i { width:8px;height:8px; }.circle { border-radius:50%; }.diamond { transform:rotate(45deg); }
.empty { padding:32px 8px; text-align:center; }
summary { cursor:pointer;color:var(--bax-soft); }.table-wrap { max-height:320px;overflow:auto; }
table { border-collapse:collapse; width:100%; }
td,th { padding:5px 8px; text-align:right; border-bottom:1px solid var(--bax-border); }
td:nth-child(-n+2),th:nth-child(-n+2) { text-align:left; }
</style>
