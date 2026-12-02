<script setup lang="ts">
// 一场比赛的战后分析。数据在 Rust 里统计好（bax-core::report），这里只负责画。
import type { EChartsCoreOption } from "echarts/core";
import { computed, ref, useId, watch } from "vue";

import type { HistoryRow } from "../shared/bindings/HistoryRow";
import type { MatchReportView } from "../shared/bindings/MatchReportView";
import { deploymentModels } from "./deployment-models";
import type { PlayerReport } from "../shared/bindings/PlayerReport";
import type { Team } from "../shared/bindings/Team";
import { archivedReplay, commands, errorText, useSnapshot } from "../shared/engine";
import { appearanceRevision } from "../shared/skin";
import {
  compositionGroups,
  count,
  mmss,
  rating,
  ratio,
  teamNames,
  unitClassNames,
} from "../shared/format";
import EChart from "./EChart.vue";
import HistoryLogToolbar from "./HistoryLogToolbar.vue";
import MatchTag from "../shared/MatchTag.vue";
import SupplyAnalysis from "./SupplyAnalysis.vue";
import SortieExplorer from "./SortieExplorer.vue";
import { openPlayer } from "./navigation";
import MaggotRating from "../shared/MaggotRating.vue";
import UnitPreferenceBadge from "../shared/UnitPreferenceBadge.vue";
import { usePlayerValues } from "../shared/usePlayerValues";
import { shown } from "../shared/player-display";
import { useMaggotRatings } from "../shared/useMaggotRatings";
import { matchModeNames } from "../shared/match-presentation";
import ReplayUnitList from "./ReplayUnitList.vue";
import { replayPlayerName, useMatchReplay } from "./useMatchReplay";

const props = defineProps<{ id: number; perspectiveId?: number; previewMap?: string | null; row?: HistoryRow | null }>();
const emit = defineEmits<{ requested: [] }>();

const snapshot = useSnapshot();
const view = ref<MatchReportView | null>(null);
const preferences = usePlayerValues(() => shown(snapshot.value, "history", "unitPreference")
  ? view.value?.analysis?.players.map(p => p.id) ?? [] : [], commands.unitPreferences);
const maggotRatings = useMaggotRatings(() => shown(snapshot.value, "history", "rating") ? view.value?.analysis?.players.map(p => p.id) ?? [] : []);
const loading = ref(false);
const failure = ref<string | null>(null);
const expanded = ref<number | null>(null);
const requesting = ref(false);
const selectedRange = ref<[number, number] | null>(null);

const isCancelled = () => props.row?.report.state === "cancelled";
const { replay, destructions, listLoading, listError, loadDestructions, busy: replayBusy, error: replayError, read: readReplay, reveal: revealReplay, byPlayer: replayPlayers, targets } =
  useMatchReplay(() => isCancelled() ? null : props.id);
const replayPrefix = useId();
const replayExpanded = ref(new Set<number>());
watch(() => props.id, () => replayExpanded.value.clear(), { flush: "sync" });
function toggleReplayPlayer(id: number) {
  if (!destructions.value) return;
  if (replayExpanded.value.has(id)) replayExpanded.value.delete(id);
  else replayExpanded.value.add(id);
}

let loadRevision = 0;
async function load() {
  const revision = ++loadRevision;
  if (isCancelled()) { view.value = null; loading.value = false; return; }
  const id = props.id;
  void loadDestructions();
  loading.value = true;
  failure.value = null;
  try {
    const result = await commands.matchReport(id);
    if (revision === loadRevision && props.id === id && !isCancelled()) view.value = result;
  } catch (error) {
    if (revision === loadRevision) failure.value = errorText(error);
  } finally {
    if (revision === loadRevision) loading.value = false;
  }
}

watch(
  [() => props.id, () => props.row?.report.state],
  () => {
    view.value = null;
    expanded.value = null;
    selectedRange.value = null;
    void load();
  },
  { immediate: true },
);
// 归档情况变了（新战报、单位目录更新）就重新读
watch(archivedReplay, (file) => {
  if (file?.matchId === props.id) void load();
});
watch(
  () => snapshot.value?.archive.seq,
  () => void load(),
);

async function requestNow() {
  if (props.row?.report.state === "cancelled") return;
  requesting.value = true;
  try {
    await commands.fetchReport(props.id);
    emit("requested");
  } catch (error) {
    failure.value = errorText(error);
  } finally {
    requesting.value = false;
  }
}

// ------------------------------------------------------------ 队伍与颜色

function cssVar(name: string): string {
  return getComputedStyle(document.documentElement).getPropertyValue(name).trim();
}

const colors = computed(() => {
  // 依赖外观：换皮肤或改了个人颜色、字号后重新取值，图表跟着换
  void appearanceRevision.value;
  const scale = Number(cssVar("--bax-font-scale"));
  return {
    /** 图表文字按主窗口字号缩放 */
    fontScale: Number.isFinite(scale) && scale > 0 ? scale : 1,
    fg: cssVar("--bax-fg"),
    muted: cssVar("--bax-muted"),
    faint: cssVar("--bax-faint"),
    grid: cssVar("--bax-border"),
    surface: cssVar("--bax-surface"),
    surface2: cssVar("--bax-surface-2"),
    friend: cssVar("--bax-friend"),
    foe: cssVar("--bax-foe"),
    alpha: cssVar("--bax-alpha"),
    bravo: cssVar("--bax-bravo"),
  };
});

const selfTeam = computed<Team | null>(() => {
  const v = view.value;
  if (!v?.analysis) return null;
  if (props.perspectiveId != null) return v.analysis.players.find(p => p.id === props.perspectiveId)?.team ?? null;
  const me = v.analysis.players.find((p) => p.id === v.selfId);
  return me?.team ?? v.selfTeam ?? null;
});

/** 本方在前。 */
const teamOrder = computed<Team[]>(() => (selfTeam.value === "bravo" ? ["bravo", "alpha"] : ["alpha", "bravo"]));

function teamLabel(team: Team): string {
  const mine = selfTeam.value;
  if (props.perspectiveId != null && (mine === "alpha" || mine === "bravo")) return team === mine ? `玩家所在队（${teamNames[team]}）` : `对手（${teamNames[team]}）`;
  if (mine === "alpha" || mine === "bravo") return team === mine ? `本方（${teamNames[team]}）` : `对方（${teamNames[team]}）`;
  return teamNames[team];
}

function teamColor(team: Team | null): string {
  const mine = selfTeam.value;
  if (mine === "alpha" || mine === "bravo") return team === mine ? colors.value.friend : colors.value.foe;
  return team === "bravo" ? colors.value.bravo : colors.value.alpha;
}

const players = computed<PlayerReport[]>(() => {
  const v = view.value;
  if (!v?.analysis) return [];
  const order = teamOrder.value;
  return [...v.analysis.players].sort(
    (a, b) => order.indexOf(a.team ?? "spectators") - order.indexOf(b.team ?? "spectators"),
  );
});

const scoreboard = computed(() => players.value
  .map(p => ({ ...p, delta: view.value?.mode === "ranked" ? eloDelta(p) : "" }))
  .sort((a, b) => (b.destructionScore ?? -1) - (a.destructionScore ?? -1)));

const extraReplayPlayers = computed(() => {
  const displayed = new Set(players.value.filter(p => p.team === "alpha" || p.team === "bravo").map(p => p.id));
  return destructions.value?.players.filter(p => p.id == null || !displayed.has(p.id)) ?? [];
});

function name(p: Pick<PlayerReport, "name" | "id">): string {
  return p.name ?? `ID ${p.id}`;
}



const result = computed(() => {
  const v = view.value;
  const mine = selfTeam.value;
  if (!v?.analysis?.winner || (mine !== "alpha" && mine !== "bravo")) return null;
  return v.analysis.winner === mine ? "胜" : "负";
});

function date(at: number | null | undefined): string {
  if (at == null) return "–";
  return new Date(at).toLocaleString("zh-CN", { hour12: false, month: "2-digit", day: "2-digit", hour: "2-digit", minute: "2-digit" });
}

function escape(text: string): string {
  return text.replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);
}

function eloDelta(p: PlayerReport): string {
  if (p.oldRating == null || p.newRating == null) return "";
  const d = Math.round(p.newRating - p.oldRating);
  return d > 0 ? `+${d}` : String(d);
}

// ------------------------------------------------------------ 图表

const axisCommon = computed(() => ({
  axisLine: { lineStyle: { color: colors.value.faint } },
  axisTick: { show: false },
  axisLabel: { color: colors.value.muted, fontSize: 11 * colors.value.fontScale },
  splitLine: { lineStyle: { color: colors.value.grid } },
}));

const tooltipCommon = computed(() => ({
  backgroundColor: colors.value.surface2,
  borderColor: colors.value.grid,
  textStyle: { color: colors.value.fg, fontSize: 12 * colors.value.fontScale },
  confine: true,
}));

/** 纵轴的玩家名：文字用正文颜色，前面一小块队伍颜色。 */
function playerAxisLabel(rows: PlayerReport[]) {
  const c = colors.value;
  return {
    color: c.fg,
    fontSize: 11 * c.fontScale,
    formatter: (_value: string, i: number) => {
      const value = name(rows[i]);
      const short = value.length > 14 ? `${value.slice(0, 13)}…` : value;
      return `{t${rows[i]?.team === teamOrder.value[0] ? 0 : 1}|▍}${short}`;
    },
    rich: {
      t0: { color: teamColor(teamOrder.value[0]), padding: [0, 4, 0, 0] },
      t1: { color: teamColor(teamOrder.value[1]), padding: [0, 4, 0, 0] },
    },
  };
}

function cumulativeValues(values: number[]): [number, number][] {
  const points: [number, number][] = [[0, 0]];
  let total = 0;
  values.forEach((value, index) => {
    total += value;
    points.push([index + 1, total]);
  });
  return points;
}

const curveKeys = computed(() => teamOrder.value.flatMap(team =>
  (["净出兵", "损失"] as const).map(metric => ({name:`${teamNames[team]} ${metric}`, team, loss:metric === "损失"}))));
const hiddenCurves = ref<string[]>([]);
function toggleCurve(key: string) {
  hiddenCurves.value = hiddenCurves.value.includes(key)
    ? hiddenCurves.value.filter(name => name !== key) : [...hiddenCurves.value, key];
}

const curveOption = computed<EChartsCoreOption | null>(() => {
  const v = view.value;
  if (!v?.analysis) return null;
  const { minutes, teams, sorties, players } = v.analysis;
  const ownerTeam = new Map(players.map(p => [p.id, p.team]));
  const series = teamOrder.value.flatMap(team => {
    const deployed = teams.find(t => t.team === team)?.valueByMinute ?? [];
    const lost = Array<number>(minutes).fill(0);
    for (const sortie of sorties) {
      if (sortie.refunded || sortie.deathSecs == null || ownerTeam.get(sortie.player) !== team) continue;
      const minute = Math.min(Math.floor(sortie.deathSecs / 60), minutes - 1);
      lost[minute] += sortie.cost;
    }
    const line = { type:"line", showSymbol:false, color:teamColor(team), emphasis:{focus:"series"} };
    return [
      { ...line, name:`${teamNames[team]} 净出兵`, data:cumulativeValues(deployed), lineStyle:{width:2} },
      { ...line, name:`${teamNames[team]} 损失`, data:cumulativeValues(lost), lineStyle:{width:2,type:"dashed"} },
    ];
  });
  return {
    animation:false,
    grid:{left:56,right:24,top:12,bottom:28},
    tooltip: {
      ...tooltipCommon.value,
      trigger: "axis",
      axisPointer: { type: "line", lineStyle: { color: colors.value.faint } },
      formatter: (items: { seriesName: string; value: [number, number]; color: string }[]) => {
        if (!items.length) return "";
        const head = `开局后第 ${items[0].value[0]} 分钟末`;
        const rows = items.map((i) => `<span style="color:${i.color}">■</span> ${escape(i.seriesName)}　${count(i.value[1])}`);
        return [head, ...rows].join("<br>");
      },
    },
    xAxis: { type: "value", min: 0, max: v.analysis.minutes, minInterval: 1, ...axisCommon.value, splitLine: { show: false }, axisLabel: { ...axisCommon.value.axisLabel, formatter: "{value} 分" } },
    yAxis: { type: "value", ...axisCommon.value },
    series: series.filter(line => !hiddenCurves.value.includes(line.name)).map((line, index) => {
      const range = selectedRange.value;
      if (index || !range) return line;
      if (range[0] === range[1]) return { ...line, markLine: { silent:true, symbol:"none", label:{show:false},
        lineStyle:{ color:colors.value.fg, width:1 }, data:[{xAxis:range[0] / 60}] } };
      return { ...line, markArea: { silent:true, itemStyle:{color:colors.value.fg, opacity:0.05},
        data:[[{xAxis:range[0] / 60}, {xAxis:range[1] / 60}]] } };
    }),
  };
});

/** 每人的兵种构成。 */
const visibleComposition = ref(compositionGroups.map(g => g.key));
const compositionMetrics = {
  value: { name: "出兵价值", hint: "累计所选出兵单位的估算成本。" },
  damage: { name: "伤害", hint: "统计所选出兵单位整次存续期间的伤害。" },
  lossValue: { name: "损失价值", hint: "累计已阵亡且未回收单位的估算成本，按出兵者归属。" },
  count: { name: "出兵次数", hint: "每次出兵分别计数，重复返场单独计次。" },
};
const compositionMetric = ref<keyof typeof compositionMetrics>("value");
const compositionOptions = Object.entries(compositionMetrics).map(([value, metric]) => ({ value, label: metric.name }));
const reduceMotion = window.matchMedia("(prefers-reduced-motion: reduce)");
function toggleComposition(key: string) {
  visibleComposition.value = visibleComposition.value.includes(key)
    ? visibleComposition.value.filter(value => value !== key) : [...visibleComposition.value, key];
}
function selectComposition(key: string) {
  if (compositionGroups.some(g => g.key === key)) visibleComposition.value = [key];
}
const compositionOption = computed<EChartsCoreOption | null>(() => {
  const v = view.value;
  if (!v?.analysis) return null;
  const rows = players.value;
  const totals = rows.map((p) => p.composition.reduce((s, c) => s + c[compositionMetric.value], 0));
  const series = compositionGroups.map((group) => ({
    id: group.key,
    name: group.name,
    type: "bar",
    stack: "value",
    stackOrder: "seriesAsc",
    color: group.color,
    barWidth: 14,
    itemStyle: { borderColor: colors.value.surface, borderWidth: 1 },
    emphasis: { focus: "series" },
    data: rows.map((p) =>
      visibleComposition.value.includes(group.key) ? p.composition.filter((c) => group.classes.includes(c.class)).reduce((s, c) => s + c[compositionMetric.value], 0) : 0,
    ),
  }));
  return {
    animation: !reduceMotion.matches,
    animationDuration: 240,
    animationDurationUpdate: 240,
    animationEasingUpdate: "cubicOut",
    grid: { left: 130, right: 24, top: 12, bottom: 28 },
    tooltip: {
      ...tooltipCommon.value,
      trigger: "item",
      enterable: true,
      formatter: (item: { seriesId: string; seriesName: string; dataIndex: number; value: number; color: string }) => {
        const p = rows[item.dataIndex];
        const total = totals[item.dataIndex] || 1;
        const group = compositionGroups.find(g => g.key === item.seriesId);
        const metric = compositionMetric.value === "value" ? "deployedScore" : compositionMetric.value;
        const models = [...deploymentModels(p.units.filter(u => group?.classes.includes(u.class))).values()]
          .sort((a,b) => b[metric] - a[metric]);
        const valueText = (value: number) => value.toLocaleString("zh-CN", { maximumFractionDigits: 2 });
        const details = models.map(u => "<div>" + escape(u.unitName) + "　" + valueText(u[metric]) + "</div>").join("");
        return escape(name(p)) + " · " + escape(item.seriesName) + "<br>" + compositionMetrics[compositionMetric.value].name
          + "　" + valueText(item.value) + "（" + Math.round(item.value / total * 100) + "%）"
          + '<div style="max-height:36vh;overflow:auto;margin-top:6px">' + details + "</div>";
      },
    },
    xAxis: { type: "value", ...axisCommon.value },
    yAxis: {
      type: "category",
      inverse: true,
      data: rows.map((p) => String(p.id)),
      ...axisCommon.value,
      splitLine: { show: false },
      axisLabel: playerAxisLabel(rows),
    },
    series,
  };
});

const compositionHeight = computed(() => players.value.length * 26 + 46);

function pendingText(row: HistoryRow | null | undefined): string {
  const r = row?.report;
  if (!r) return "还没有这场比赛的战报。";
  switch (r.state) {
    case "cancelled":
      return "这场比赛在准备阶段取消，不获取战报。";
    case "pending":
      return `正在等数据源收录战报：已经试了 ${r.attempts} 次，${date(r.nextAt)} 再试。`;
    case "gaveUp":
      return `试了 ${r.attempts} 次都没有取到战报${r.lastError ? `（${r.lastError}）` : ""}，不再自动尝试。`;
    default:
      return "还没有这场比赛的战报。";
  }
}
</script>

<template>
  <section class="card report">
    <div class="row head">
      <h2>{{ previewMap ?? view?.map ?? row?.map ?? (view?.analysis?.mapId != null ? `地图 #${view.analysis.mapId}` : "战报") }}</h2>
      <span class="hint num">对局 ID {{ id }}</span>
      <HistoryLogToolbar :match-id="id" :player-preview="perspectiveId != null" :cancelled="row?.report.state === 'cancelled'" />
    </div>
    <p v-if="failure" class="error">{{ failure }}</p>
    <template v-if="view && !view.analysis">
      <p class="hint">{{ view.mode === "unknown" ? "模式未确认" : matchModeNames[view.mode] }} · 已归档。专精识别和战报统计仅适用于多人对战。</p>
    </template>
    <template v-else-if="view?.analysis">
      <div class="row head">
        <span class="hint">{{ matchModeNames[view.mode] }} · {{ view.analysis.teams[0]?.players ?? 0 }} v {{ view.analysis.teams[1]?.players ?? 0 }}<template v-if="view.mode === 'custom'"> · 不计入玩家统计</template></span>
        <MatchTag v-if="view.isDraw" kind="draw" />
        <span v-else-if="result" class="result" :class="result === '胜' ? 'win' : 'loss'">{{ result }}</span>
        <span class="hint">
          {{ date(view.analysis.startTime) }} ·
          时长 {{ view.analysis.durationSecs != null ? mmss(view.analysis.durationSecs * 1000) : "–" }}
        </span>
      </div>
      <p v-if="view.spectators.length" class="hint">旁观者 {{ view.spectators.length }} 人：<template v-for="(p, i) in view.spectators" :key="p.id"><span v-if="i">、</span><a class="name" href="#" @click.prevent="openPlayer(p.id)">{{ p.name ?? `ID ${p.id}` }}</a></template></p>
      <p v-if="view.aiPlayers.some(n => n > 0)" class="hint">AI：Alpha {{ view.aiPlayers[0] }} · Bravo {{ view.aiPlayers[1] }}；下方统计为真人玩家。</p>

      <div class="teams">
        <div v-for="team in teamOrder" :key="team" class="team" :style="{ borderTopColor: teamColor(team) }">
          <template v-for="t in view.analysis.teams.filter((x) => x.team === team)" :key="t.team">
            <div class="row">
              <strong>{{ teamLabel(team) }}</strong>
              <span v-if="t.won != null" :class="t.won ? 'ok' : 'hint'">{{ t.won ? "获胜" : "失败" }}</span>
              <span class="hint">{{ t.players }} 人 · 均分 {{ rating(t.avgRating) }}</span>
              <span class="points num">{{ t.points == null ? "–" : count(t.points) + " 分" }}</span>
            </div>
            <dl class="figures">
              <div><dt>出兵价值</dt><dd class="num">{{ count(t.deployedValue) }} 分</dd></div>
              <div><dt>击毁价值</dt><dd class="num">{{ count(t.destructionScore) }} 分</dd></div>
              <div><dt>损失价值</dt><dd class="num">{{ count(t.lossesScore) }} 分</dd></div>
              <div><dt>击毁 / 损失</dt><dd class="num">{{ count(t.destruction) }} / {{ count(t.losses) }}</dd></div>
              <div><dt>占点</dt><dd class="num">{{ count(t.objectives) }}</dd></div>
              <div><dt>补给消耗</dt><dd class="num">{{ count(t.supplyConsumed) }} kg</dd></div>
            </dl>
            <table v-if="t.players" class="team-stats" :aria-label="`${teamLabel(team)}玩家战绩`">
              <thead>
                <tr>
                  <th scope="col" class="left">{{ view.mode === 'ranked' ? '玩家 / ELO' : '玩家' }}</th>
                  <th scope="col">摧毁分</th>
                  <th scope="col">损失分</th>
                  <th scope="col" title="摧毁分 ÷ 损失分">K/D</th>
                  <th scope="col">占点</th>
                </tr>
              </thead>
              <tbody>
                <template v-for="p in scoreboard.filter(p => p.team === team)" :key="p.id">
                  <tr :class="{ self: p.id === (perspectiveId ?? view.selfId), 'replay-player': destructions }" @click="toggleReplayPlayer(p.id)">
                    <th scope="row" class="left">
                      <div class="score-player">
                        <button v-if="destructions" type="button" class="disclose" :aria-label="`${name(p)}的单位摧毁明细`"
                          :aria-expanded="replayExpanded.has(p.id)" :aria-controls="`${replayPrefix}-${p.id}`" @click.stop="toggleReplayPlayer(p.id)">
                          <span aria-hidden="true">{{ replayExpanded.has(p.id) ? '▾' : '▸' }}</span>
                        </button>
                        <a class="name" href="#" :title="name(p)" @click.prevent.stop="openPlayer(p.id)">{{ name(p) }}</a>
                        <span v-if="p.delta" class="num delta" :class="{ up: Number(p.delta) > 0, down: Number(p.delta) < 0 }"
                          :title="`ELO ${rating(p.oldRating)} → ${rating(p.newRating)}`" :aria-label="`ELO 变化 ${p.delta}`">{{ p.delta }}</span>
                      </div>
                    </th>
                    <td class="num">{{ count(p.destructionScore) }}</td>
                    <td class="num">{{ count(p.lossesScore) }}</td>
                    <td class="num">{{ ratio(p.destructionScore != null && p.lossesScore != null && p.lossesScore > 0 ? p.destructionScore / p.lossesScore : null) }}</td>
                    <td class="num">{{ count(p.objectives) }}</td>
                  </tr>
                  <tr v-if="replayExpanded.has(p.id)" :id="`${replayPrefix}-${p.id}`">
                    <td colspan="5"><ReplayUnitList :units="replayPlayers.get(p.id)?.units ?? []" :targets="targets" /></td>
                  </tr>
                </template>
              </tbody>
            </table>
          </template>
        </div>
      </div>
    </template>
    <section v-if="!isCancelled()" class="replay-panel" aria-label="对局回放">
      <div class="row">
        <h3>对局回放</h3>
        <span v-if="destructions" class="hint">{{ destructions.deathCount }} 条摧毁记录</span>
        <span v-else-if="listLoading" class="hint" role="status">正在读取摧毁列表…</span>
        <span v-else-if="listError" class="hint" :title="listError">摧毁列表读取失败 <button @click="loadDestructions">重试</button></span>
        <span v-else class="hint">暂无摧毁列表</span>
        <div class="replay-actions">
          <button type="button" :disabled="!!replayBusy" @click="readReplay('import')">选择本机回放…</button>
          <button v-if="!replay" type="button" :disabled="!!replayBusy" @click="readReplay('download')">下载本场回放</button>
          <button v-else type="button" :title="replay.path" :disabled="!!replayBusy" @click="revealReplay">打开文件位置</button>
        </div>
      </div>
      <p v-if="replayBusy" class="hint" role="status">{{ replayBusy }}</p>
      <p v-else-if="replayError" class="error" role="alert">{{ replayError }}</p>
      <p v-else-if="!replay" class="hint">本机未找到本场回放。</p>
      <details v-for="p in extraReplayPlayers" :key="p.id ?? 'unknown'" class="replay-extra">
        <summary>{{ replayPlayerName(p) }} · 单位摧毁明细</summary>
        <ReplayUnitList :units="p.units" :targets="targets" />
      </details>
    </section>

    <template v-if="view?.analysis">
      <h3>累计净出兵与损失价值</h3>
      <p class="hint">实线为净出兵价值，虚线为阵亡单位的累计估算价值，均按原出兵者归队。</p>
      <div class="curve-switches" role="group" aria-label="价值曲线">
        <button v-for="key in curveKeys" :key="key.name" type="button" :aria-pressed="!hiddenCurves.includes(key.name)" @click="toggleCurve(key.name)">
          <i aria-hidden="true" :class="{ dashed:key.loss }" :style="{borderColor:teamColor(key.team)}" />{{ key.name }}
        </button>
      </div>
      <EChart v-if="curveOption" :option="curveOption" :height="220" label="双方累计净出兵价值（实线）与损失价值（虚线）" />

      <SortieExplorer :key="view.analysis.matchId" :analysis="view.analysis" :players="players" :teams="teamOrder"
        :team-label="teamLabel" :team-color="teamColor" @range="(start, end) => selectedRange = [start, end]" />
      <section aria-label="兵种构成">
        <div class="row composition-head">
          <h3>兵种构成</h3>
          <label>统计 <select v-model="compositionMetric">
            <option v-for="metric in compositionOptions" :key="metric.value" :value="metric.value">{{ metric.label }}</option>
          </select></label>
          <button @click="visibleComposition = compositionGroups.map(g => g.key)">全选类型</button>
          <button @click="visibleComposition = []">清空类型</button>
        </div>
        <p class="hint">全场统计。{{ compositionMetrics[compositionMetric].hint }}</p>
        <ul class="composition-legend" aria-label="兵种类别，按条形图从左到右排列">
          <li v-for="group in compositionGroups" :key="group.key">
            <button :aria-pressed="visibleComposition.includes(group.key)" @click="toggleComposition(group.key)">
              <i :style="{ background: group.color }" />{{ group.name }}
            </button>
          </li>
        </ul>
        <EChart v-if="compositionOption && players.length" animated-updates :option="compositionOption" :height="compositionHeight"
          :label="'每名玩家各兵种的' + compositionMetrics[compositionMetric].name" @select="selectComposition" />
        <p v-else class="hint">暂无玩家记录。</p>
      </section>
      <SupplyAnalysis :key="'supply-'+view.analysis.matchId" :players="view.supply" :teams="teamOrder" :team-label="teamLabel" :team-color="teamColor" />

      <h3>玩家</h3>
      <div class="table-scroll"><table>
        <thead>
          <tr>
            <th class="left">玩家</th>
            <th>ELO</th>
            <th>出兵价值</th>
            <th>击毁价值</th>
            <th>损失价值</th>
            <th>击毁 / 损失</th>
            <th>占点</th>
            <th>补给消耗</th>
            <th>出兵次数</th>
            <th>阵亡</th>
            <th>最后出兵</th>
          </tr>
        </thead>
        <tbody>
          <template v-for="p in players" :key="p.id">
            <tr class="player" tabindex="0" :aria-expanded="expanded === p.id" :aria-controls="`player-units-${p.id}`" :class="{ self: p.id === (perspectiveId ?? view.selfId), open: expanded === p.id }" @click="expanded = expanded === p.id ? null : p.id" @keydown.enter.self="expanded = expanded === p.id ? null : p.id" @keydown.space.self.prevent="expanded = expanded === p.id ? null : p.id">
              <td class="left">
                <span class="swatch" :style="{ background: teamColor(p.team) }" />
                <a href="#" class="name" title="打开玩家档案" @click.prevent.stop="openPlayer(p.id)">{{ name(p) }}</a>
                <UnitPreferenceBadge :preference="preferences[p.id]" />
                <MaggotRating :rating="maggotRatings[p.id]" />
                <span v-if="p.deserter" class="flag" title="游戏记录的离场">离场</span>
              </td>
              <td class="num">
                {{ rating(p.oldRating) }}<span v-if="eloDelta(p)" class="delta" :class="{ up:Number(eloDelta(p)) > 0, down:Number(eloDelta(p)) < 0 }"> {{ eloDelta(p) }}</span>
              </td>
              <td class="num strong">{{ count(p.deployedValue) }}</td>
              <td class="num">{{ count(p.destructionScore) }}</td>
              <td class="num">{{ count(p.lossesScore) }}</td>
              <td class="num">{{ count(p.destruction) }} / {{ count(p.losses) }}</td>
              <td class="num">{{ count(p.objectives) }}</td>
              <td class="num">{{ count(p.supplyConsumed) }}<template v-if="p.supplyConsumed != null"> kg</template></td>
              <td class="num">{{ p.sorties }}<span v-if="p.refunded" class="hint">（回收 {{ p.refunded }}）</span></td>
              <td class="num">{{ p.dead }}</td>
              <td class="num">{{ p.lastSpawnSecs != null ? mmss(p.lastSpawnSecs * 1000) : "–" }}</td>
            </tr>
            <tr v-if="expanded === p.id" :id="`player-units-${p.id}`" class="units-row">
              <td colspan="11">
                <table class="units">
                  <thead>
                    <tr>
                      <th class="left">单位</th>
                      <th class="left">兵种</th>
                      <th>次数</th>
                      <th>回收</th>
                      <th>阵亡</th>
                      <th>击毁</th>
                      <th>伤害</th>
                      <th>估算价值</th>
                      <th>首次出兵</th>
                    </tr>
                  </thead>
                  <tbody>
                    <tr v-for="u in p.units" :key="u.variantKey">
                      <td class="left">{{ u.unitName }}</td>
                      <td class="left hint">{{ unitClassNames[u.class] }}</td>
                      <td class="num">{{ u.count }}</td>
                      <td class="num">{{ u.refunded || "" }}</td>
                      <td class="num">{{ u.dead }}</td>
                      <td class="num">{{ u.kills }}</td>
                      <td class="num">{{ count(u.damage) }}</td>
                      <td class="num">{{ count(u.value) }}</td>
                      <td class="num">{{ u.firstSpawnSecs != null ? mmss(u.firstSpawnSecs * 1000) : "–" }}</td>
                    </tr>
                  </tbody>
                </table>
                <p v-if="p.transferredOut" class="hint">其中 {{ p.transferredOut }} 个单位转交给了队友。</p>
              </td>
            </tr>
          </template>
        </tbody>
      </table></div>

      <p class="hint foot">
        队伍与玩家的合计使用本场战报的原始统计。单位与兵种的价值按单位目录的基础价格估算，
        并按每人官方的出兵价值等比例缩放，不含改装选项的差别。点玩家一行展开他的单位明细。
      </p>
      <p v-if="!view.analysis.catalogComplete" class="error">
        {{ view.catalogFetchedAt == null ? "还没有单位目录，" : "有单位不在单位目录里，" }}单位名称和估算价值可能不全。
      </p>
    </template>
    <template v-else-if="!view && !loading">
      <p class="hint">{{ pendingText(row) }}</p>
      <button v-if="row?.report.state !== 'cancelled'" class="primary" :disabled="requesting" @click="requestNow">{{ requesting ? "正在请求…" : "立即获取战报" }}</button>
    </template>
    <p v-else-if="!view" class="hint">正在读取…</p>
  </section>
</template>

<style scoped>
.replay-panel { margin-top: 16px; padding: 12px; border: 1px solid var(--bax-border); border-radius: var(--bax-radius-sm); }
.replay-panel h3, .replay-panel p { margin: 0; }
.replay-panel p, .replay-extra { margin-top: 6px; }
.replay-actions { display: flex; flex-wrap: wrap; gap: 6px; margin-inline-start: auto; }
.replay-player, .replay-extra summary { cursor: pointer; }
.team-stats .disclose { flex: none; padding: 0; min-width: 24px; min-height: 24px; border: 0; background: transparent; color: var(--bax-accent-text); }
.replay-player:hover { background: var(--bax-surface); }
.curve-switches {display:flex;flex-wrap:wrap;gap:4px 10px;}
.curve-switches button {display:inline-flex;align-items:center;gap:6px;background:transparent;color:var(--bax-fg);padding:4px;border:0;}
.curve-switches button[aria-pressed="false"] {color:var(--bax-muted);text-decoration:line-through;}
.curve-switches i {width:30px;border-top:2px solid;}
.curve-switches i.dashed {border-top-style:dashed;}
.curve-switches button[aria-pressed="false"] i {opacity:.4;}
.composition-legend { display: flex; flex-wrap: wrap; gap: 8px 16px; padding: 0; margin: 12px 0 4px; list-style: none; color: var(--bax-fg); font-size: calc(12px * var(--bax-font-scale)); }
.report h3 { color: var(--bax-fg); font-size: calc(14px * var(--bax-font-scale)); }
.composition-head { margin-top: 20px; font-size: calc(12px * var(--bax-font-scale)); }
.composition-head h3 { margin: 0 auto 0 0; }
.composition-head label { display: flex; align-items: center; gap: 8px; }
.composition-head select { background: var(--bax-surface-2); color: var(--bax-fg); border: 1px solid var(--bax-faint); padding: 4px; border-radius: var(--bax-radius-xs); }
.composition-legend button { display: inline-flex; align-items: center; gap: 5px; padding: 4px 0; border: 0; background: transparent; color: inherit; font: inherit; }
.composition-legend button[aria-pressed="false"] { color: var(--bax-muted); text-decoration: line-through; }
.composition-legend button[aria-pressed="false"] i { opacity: .3; }
.composition-legend button:focus-visible { outline: 2px solid var(--bax-accent); outline-offset: 3px; }
.composition-legend i { width: 10px; height: 10px; flex: none; border-radius: min(2px, var(--bax-radius-xs)); }
.report {
  min-width: 0;
}
.table-scroll { overflow-x: auto; scrollbar-color: var(--bax-faint) var(--bax-surface); }
@media (max-width: 650px) {
  .report { padding: 12px; }
  .teams { grid-template-columns: 1fr !important; }
}

.head h2 {
  margin: 0;
}

.result {
  padding: 1px 10px;
  border-radius: var(--bax-radius-xs);
  font-weight: 600;
  font-size: calc(13px * var(--bax-font-scale));
}

.result.win {
  background: color-mix(in srgb, var(--bax-good) 15%, transparent);
  color: var(--bax-good);
}

.result.loss {
  background: color-mix(in srgb, var(--bax-bad) 15%, transparent);
  color: var(--bax-bad);
}

.teams {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(min(100%, calc(320px * var(--bax-font-scale))), 1fr));
  gap: calc(12px * var(--bax-density));
  margin-top: calc(16px * var(--bax-density));
}

.team {
  padding: calc(10px * var(--bax-density)) calc(12px * var(--bax-density));
  border: 1px solid var(--bax-border);
  border-top: 2px solid;
  border-radius: var(--bax-radius-sm);
  background: var(--bax-surface-2);
}

.points {
  margin-left: auto;
  font-size: calc(18px * var(--bax-font-scale));
  font-weight: 600;
  color: var(--bax-value);
}

.figures {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 6px 12px;
  margin: 8px 0 0;
}

.figures dt {
  font-size: calc(12px * var(--bax-font-scale));
  color: var(--bax-muted);
}

.figures dd {
  margin: 0;
  font-weight: 600;
}

.team-stats {
  margin-top: calc(12px * var(--bax-density));
  border-top: 1px solid var(--bax-border);
  table-layout: fixed;
}

.team-stats thead th:first-child {
  width: 42%;
}

.team-stats :is(th, td) {
  padding-inline: 0 0.6em;
}

.team-stats :is(th, td):last-child {
  padding-right: 0;
}

.team-stats tbody th {
  color: var(--bax-fg);
  font: inherit;
}

.score-player { display:flex; align-items:center; gap:4px; min-width:0; }
.score-player .delta { flex:none; font-weight:600; }

.team-stats .name {
  min-width:0;
  overflow: hidden;
  text-overflow: ellipsis;
}

.team-stats tbody tr:last-child > * {
  border-bottom: 0;
}

table {
  width: 100%;
  border-collapse: collapse;
  font-size: calc(13px * var(--bax-font-scale));
}

th,
td {
  padding: calc(4px * var(--bax-density)) 8px;
  text-align: right;
  white-space: nowrap;
  border-bottom: 1px solid var(--bax-border);
}

th {
  font-weight: 500;
  font-size: calc(12px * var(--bax-font-scale));
  color: var(--bax-muted);
}

.left {
  text-align: left;
}

tr.player {
  cursor: pointer;
}

tr.player.open {
  background: var(--bax-surface-2);
}
tr.player:focus-visible { outline: 2px solid var(--bax-accent); outline-offset: -2px; }

tr.self .name {
  font-weight: 600;
}

.swatch {
  display: inline-block;
  width: 3px;
  height: 12px;
  margin-right: 6px;
  vertical-align: -1px;
  border-radius: 1px;
}

.name {
  color: inherit;
  text-decoration: none;
}

.name:hover {
  color: var(--bax-accent-text);
  text-decoration: underline;
}

.flag {
  margin-left: 6px;
  padding: 0 5px;
  border-radius: min(3px, var(--bax-radius-xs));
  font-size: calc(11px * var(--bax-font-scale));
  background: var(--bax-surface-2);
  color: var(--bax-muted);
  border: 1px solid var(--bax-border);
}

.strong {
  font-weight: 600;
}

.delta {
  font-size: calc(12px * var(--bax-font-scale));
}

.delta.up {
  color: var(--bax-good);
}

.delta.down {
  color: var(--bax-bad);
}

.units-row > td {
  padding: 6px 8px 12px 24px;
  background: var(--bax-surface-2);
}

.units th,
.units td {
  border-bottom-color: var(--bax-divider);
}

.foot {
  margin-top: calc(16px * var(--bax-density));
}
</style>
