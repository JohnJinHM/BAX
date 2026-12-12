<script setup lang="ts">
import { locale, tr } from "../i18n/vue";
import { computed, defineAsyncComponent, onBeforeUnmount, onMounted, ref, watch } from "vue";

import type { HistoryRow } from "../shared/bindings/HistoryRow";
import { commands, errorText, useSnapshot } from "../shared/engine";
import { mapLabel, mmss, phaseNames } from "../shared/format";
import MatchTag from "../shared/MatchTag.vue";
import HistoryLogToolbar from "./HistoryLogToolbar.vue";
import { useHistoryReplayStatus } from "./useHistoryReplayStatus";
import { clearHistoryPlayer, historyLimit, historyPageSize as PAGE, historyPlayer, historyQuery as query, selectMatch, selectedMatch } from "./navigation";

// 战后分析带着图表库，打开这一页时才加载
const ReportView = defineAsyncComponent(() => import("./ReportView.vue"));

const snapshot = useSnapshot();
const { available: replayIds, directive: vReplayStatus } = useHistoryReplayStatus();
let timer: number | undefined;
const rows = ref<HistoryRow[]>([]);
const failure = ref<string | null>(null);
const exhausted = ref(false);
const loading = ref(false);
let sequence = 0;
const openedId = ref<number | null>(null), fetching = ref(false), lookupError = ref("");
let lookupSequence = 0;
const numericId = computed(() => {
  const text = query.value.trim(), id = Number(text);
  return /^\d+$/.test(text) && Number.isSafeInteger(id) && id > 0 ? id : null;
});
async function lookup() {
  const id = numericId.value;
  if (id == null || historyPlayer.value || fetching.value) return;
  const ticket = ++lookupSequence;
  if (loading.value) { window.clearTimeout(timer); await load(); }
  if (ticket !== lookupSequence || failure.value || rows.value.length || id === openedId.value) return;
  fetching.value = true; lookupError.value = "";
  try {
    await commands.lookupMatchReport(id);
    if (ticket === lookupSequence) { openedId.value = id; selectMatch(id); }
  } catch (error) {
    if (ticket === lookupSequence) lookupError.value = errorText(error);
  } finally { if (ticket === lookupSequence) fetching.value = false; }
}

async function load(more = false) {
  if (more && (loading.value || exhausted.value)) return;
  if (more) historyLimit.value = rows.value.length + PAGE;
  const requestedRows = historyLimit.value;
  const request = ++sequence;
  loading.value = true;
  try {
    const next = more ? [...rows.value] : [];
    let atEnd = false;
    while (next.length < requestedRows) {
      const limit = Math.min(500, requestedRows - next.length);
      const page = await commands.matchHistory(limit, next.length, query.value.trim(), historyPlayer.value?.id);
      if (request !== sequence) return;
      next.push(...page);
      atEnd = page.length < limit;
      if (atEnd) break;
    }
    rows.value = next;
    exhausted.value = atEnd;
    failure.value = null;
    if (selectedMatch.value == null || ((query.value.trim() || historyPlayer.value) && selectedMatch.value !== openedId.value && !next.some(r => r.matchId === selectedMatch.value))) {
      selectedMatch.value = rows.value.find((r) => r.report.state === "ready")?.matchId ?? rows.value[0]?.matchId ?? null;
    }
  } catch (error) {
    if (request === sequence) failure.value = errorText(error);
  } finally {
    if (request === sequence) loading.value = false;
  }
}

onMounted(() => void load());
watch([query, historyPlayer], () => {
  ++lookupSequence; openedId.value = null; fetching.value = false; lookupError.value = "";
  ++sequence;
  rows.value = [];
  failure.value = null;
  loading.value = true;
  window.clearTimeout(timer);
  timer = window.setTimeout(() => void load(), 200);
});
onBeforeUnmount(() => { ++lookupSequence; ++sequence; window.clearTimeout(timer); });
// 有新比赛、新战报或者队列变了就刷新列表
watch(
  [() => snapshot.value?.archive.seq, () => snapshot.value?.current?.matchId, () => snapshot.value?.current?.phase],
  () => void load(),
);

const selectedRow = computed(() => rows.value.find((r) => r.matchId === selectedMatch.value) ?? null);
const pending = computed(() => snapshot.value?.archive.pending ?? 0);

const dateFormat = computed(() => new Intl.DateTimeFormat(locale.value, {
  hour12: false, month: "2-digit", day: "2-digit", hour: "2-digit", minute: "2-digit",
}));
function date(at: number): string {
  return dateFormat.value.format(at);
}

// 列表中使用简短状态；完整说明放进 title。
function hasReplay(row: HistoryRow): boolean {
  return row.report.state !== "cancelled" && replayIds.value.has(row.matchId);
}

function reportText(row: HistoryRow): string {
  if (hasReplay(row)) return tr("有回放");
  switch (row.report.state) {
    case "cancelled":
      return tr("取消");
    case "ready":
      return tr("有战报");
    case "pending":
      return tr("等战报");
    case "gaveUp":
      return tr("没有战报");
    case "none":
      return row.phase === "ended" ? "" : phaseNames[row.phase];
  }
}

function reportTitle(row: HistoryRow): string | undefined {
  return row.report.state === "cancelled" ? tr("准备阶段取消，不获取战报") : undefined;
}
</script>

<template>
  <div class="layout">
    <section class="card list">
      <label class="history-search">{{ tr("查询对局") }}
        <input v-model="query" type="search" :placeholder="tr('地图、玩家名、玩家或对局 ID')" @keydown.enter.prevent="!$event.isComposing && lookup()" />
      </label>
      <button v-if="historyPlayer" class="scope" :aria-label="tr('取消玩家筛选：{0}', historyPlayer.name)" @click="clearHistoryPlayer">{{ historyPlayer.name }} ×</button>
      <div class="row">
        <span v-if="pending" class="hint">{{ tr("{0} 场在等战报", pending) }}</span>
      </div>
      <p v-if="failure" class="error">{{ failure }}</p>
      <ul :aria-label="tr('比赛记录')">
        <li v-for="row in rows" :key="row.matchId">
          <button type="button" class="match-entry" :aria-current="row.matchId === selectedMatch ? 'true' : undefined"
            @click="selectMatch(row.matchId)">
            <span class="row-top">
              <MatchTag v-if="row.selfTeam === 'spectators'" kind="spectator" />
              <MatchTag v-else-if="row.report.state === 'cancelled'" kind="cancelled" />
              <MatchTag v-else-if="row.won != null" :kind="row.won ? 'win' : 'loss'" />
              <MatchTag v-if="row.isDraw && row.report.state === 'ready'" kind="draw" />
              <span class="map" :title="row.map ? mapLabel(row.map) : undefined">{{ row.map ? mapLabel(row.map) : tr("地图未知") }}</span>
              <span class="when num">{{ date(row.at) }}</span>
            </span>
            <span class="row-sub hint">
              <span class="num">ID {{ row.matchId }}</span>
              <span v-if="row.durationMs != null" class="num">{{ mmss(row.durationMs) }}</span>
              <span class="players" :title="tr('{0} 人', row.players)">
                <span class="players-full">{{ tr("{0} 人", row.players) }}</span>
                <span class="players-compact" aria-hidden="true">
                  <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" aria-hidden="true">
                    <circle cx="8" cy="4.6" r="2.4" /><path d="M3 13.5v-1a5 5 0 0 1 10 0v1" />
                  </svg>{{ row.players }}
                </span>
              </span>
              <span v-replay-status="row.report.state === 'cancelled' ? null : row.matchId"
                class="state" :class="hasReplay(row) ? 'ready' : row.report.state"
                :title="reportTitle(row) ?? reportText(row)">{{ reportText(row) }}</span>
            </span>
          </button>
        </li>
      </ul>
      <button v-if="rows.length && !exhausted" class="more" :disabled="loading" @click="load(true)">{{ tr("更多") }}</button>
      <p v-if="loading" class="hint" role="status">{{ tr("正在查询…") }}</p>
      <div v-else-if="!rows.length && !failure && numericId && !historyPlayer">
        <p v-if="openedId" class="hint" role="status">{{ tr("已打开对局 #{0}", openedId) }}</p>
        <template v-else>
          <p class="hint" role="status">{{ fetching ? tr("正在读取战报…") : tr("本机未找到此对局。") }}</p>
          <button :disabled="fetching" @click="lookup">{{ tr("按 ID 读取战报 #{0}", numericId) }}</button>
          <p v-if="lookupError" class="error" role="alert">{{ lookupError }}</p>
        </template>
      </div>
      <p v-else-if="!rows.length && !failure && (query.trim() || historyPlayer)" class="hint" role="status">{{ tr("没有找到符合条件的对局。") }}</p>
      <p v-else-if="!rows.length && !failure" class="hint">{{ tr("还没有比赛记录。展开「日志」可导入历史比赛。") }}</p>
    </section>
    <ReportView v-if="selectedMatch != null" :id="selectedMatch" :row="selectedRow" @requested="load()" />
    <section v-else class="card empty">
      <div class="row"><h2>{{ tr("战报") }}</h2><HistoryLogToolbar :match-id="null" /></div>
      <p class="hint">{{ tr("从左边选一场比赛。") }}</p>
    </section>
  </div>
</template>

<style scoped>
.layout {
  display: grid;
  grid-template-columns: calc(280px * var(--bax-font-scale)) minmax(0, 1fr);
  gap: calc(16px * var(--bax-density));
  align-items: start;
}

.list { container: history-list / inline-size; position: sticky; top: 0; max-height: calc(100vh - 40px * var(--bax-density)); overflow-y: auto; }

.history-search { display: grid; gap: 6px; }
.history-search input { width: 100%; }
.scope { margin-top: 8px; }

.list h2 {
  margin: 0;
}

ul {
  list-style: none;
  margin: calc(8px * var(--bax-density)) 0 0;
  padding: 0;
}

.match-entry {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  row-gap: calc(2px * var(--bax-density));
  width: 100%;
  text-align: left;
  color: inherit;
  font: inherit;
  background: transparent;
  border: 0;
  padding: calc(5px * var(--bax-density)) .45em;
  border-radius: var(--bax-radius-sm);
  cursor: pointer;
}

.match-entry:hover {
  background: var(--bax-surface-2);
}

.match-entry[aria-current="true"] {
  background: var(--bax-selected-bg);
  box-shadow: inset 2px 0 0 var(--bax-selected-edge);
}

.match-entry:focus-visible {
  outline: 2px solid var(--bax-accent);
  outline-offset: -2px;
}

/* 每张卡片两行，字号和密度决定行高；回放状态异步更新也不挤出第三行。 */
.row-top {
  display: flex;
  align-items: center;
  gap: 6px;
}

.map {
  flex: 1 1 auto;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.when {
  flex-shrink: 0;
  margin-left: auto;
  font-size: calc(12px * var(--bax-font-scale));
  color: var(--bax-muted);
  white-space: nowrap;
}

.row-sub {
  display: flex;
  align-items: center;
  gap: .5em;
  white-space: nowrap;
}

.row-sub > :not(.state) {
  flex-shrink: 0;
}

.state {
  margin-inline-start: auto;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
}

.players-compact { display: none; }
/* 窄栏把人数单位压成图标；辅助技术仍读出完整的本地化人数。 */
@container history-list (max-width: 19em) {
  .players { position: relative; }
  .players-full { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); }
  .players-compact { display: inline-flex; align-items: center; gap: .2em; vertical-align: top; }
  .players-compact svg { width: 1em; height: 1em; }
}

.state.ready {
  color: var(--bax-fg);
}

.state.pending {
  color: var(--bax-warn);
}

.more {
  width: 100%;
  margin-top: 8px;
}

.empty {
  min-height: 80px;
}

@media (max-width: 1180px) {
  .layout { grid-template-columns: calc(240px * var(--bax-font-scale)) minmax(380px, 1fr); }
  .layout:where(:lang(en)) { grid-template-columns: calc(274px * var(--bax-font-scale)) minmax(0, 1fr); }
  .list { padding: calc(10px * var(--bax-density)); }
}

/* Available panel width, including the user’s font scale, governs split view. */
@container workspace (max-width: 49em) {
  .layout { grid-template-columns: minmax(0, 1fr); }
  .list { position: static; max-height: min(210px, 32vh); overflow: auto; }
}

</style>
