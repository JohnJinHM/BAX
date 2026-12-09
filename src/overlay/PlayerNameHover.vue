<script setup lang="ts">
import { tr } from "../i18n/vue";
import { computed, ref, shallowRef, watch } from "vue";
import type { ProfileSummary } from "../shared/bindings/ProfileSummary";
import { commands, useAppStatus, useSnapshot } from "../shared/engine";
import { percent, rating, ratio } from "../shared/format";
import { playerArchiveRevision } from "../shared/player-archive";
import HoverTip from "../shared/HoverTip.vue";
import PlayerRadar from "../shared/PlayerRadar.vue";
import { calibratedAxes, combatAxes, leadingPreference, overviewSections, preferenceAxes } from "../shared/player-analysis";
import { useRadarBaselines } from "../shared/settings";
import PlayerUnitPreferences from "../main/PlayerUnitPreferences.vue";
import PlayerBadges from "../shared/PlayerBadges.vue";
import PlayerRatingBadge from "../shared/PlayerRatingBadge.vue";
import type { PlayerRating } from "../shared/usePlayerRatings";
import type { RosterRow } from "../shared/roster";
import type { UnitPreference } from "../shared/bindings/UnitPreference";

const props = defineProps<{ id: number; name: string; profile?: ProfileSummary | null; row?: RosterRow;
  cardPreference?: UnitPreference; cardRating?: PlayerRating; airHint?: string }>();
const snapshot = useSnapshot();
const baselines = useRadarBaselines(snapshot);
const preferredClass = computed(() => leadingPreference(props.cardPreference, calibratedAxes(preferenceAxes, baselines.value)));
const status = useAppStatus();
const items = computed(() => status.value?.overlayLocked ? [] : [{ key: "player", title: props.name, detail: "" }]);
const visible = ref(false);
let readAfter = 0;
function cardVisibility(open: boolean, focused: boolean) {
  readAfter = open && !focused ? performance.now() + 100 : 0;
  visible.value = open;
}
const readOverview = commands.playerOverview;
const overview = shallowRef<Awaited<ReturnType<typeof readOverview>>>();
const profile = computed(() => props.profile ?? overview.value?.profile);
const archiveStatus = ref("");
const preferences = computed(() => preferenceAxes.map(axis => overview.value?.preference?.percents[axis.key] ?? 0));
const sections = computed(() => overview.value ? overviewSections(overview.value.deployed, overview.value.opening) : []);
// Keep the small aggregate for this roster entry, including an in-flight read on a quick revisit.
let archive: { id: number; revision: number | undefined; result: ReturnType<typeof readOverview> } | undefined;

watch([visible, () => props.id, () => playerArchiveRevision(snapshot.value?.archive, props.id)], async ([open, id, revision], _, cleanup) => {
  if (!open) return;
  let current = true;
  cleanup(() => { current = false; });
  if (archive?.id !== id) overview.value = undefined;
  archiveStatus.value = overview.value ? "" : tr("正在读取本地战报…");
  // 先画卡片。指针扫过多行时只为停留的卡片查归档，键盘聚焦和已缓存的结果立即读取。
  const delay = readAfter - performance.now();
  if (delay > 0 && (archive?.id !== id || archive.revision !== revision)) {
    await new Promise(resolve => window.setTimeout(resolve, delay));
    if (!current) return;
  }
  if (archive?.id !== id || archive.revision !== revision) {
    archive = { id, revision, result: readOverview(id) };
  }
  const request = archive;
  request.result.then(value => {
    if (!current) return;
    overview.value = value;
    archiveStatus.value = "";
  }).catch(() => {
    if (archive === request) archive = undefined;
    if (current) {
      overview.value = undefined;
      archiveStatus.value = tr("本地战报读取失败");
    }
  });
});
</script>

<template>
  <HoverTip :items="items" :panel-width="620" @visibility="cardVisibility">
    <template #default="{ trigger }"><slot :bind="items.length ? trigger('player') : {}" /></template>
    <template #panel>
      <div class="player-overview">
        <header class="identity"><strong>{{ name }}</strong><small>ID {{ id }}</small></header>
        <p v-if="row?.note" class="player-note">{{ tr("备注：{0}", row.note) }}</p>
        <p v-if="airHint" class="air-hint">{{ airHint }}</p>
        <PlayerRatingBadge v-if="cardRating" detailed :rating="cardRating" />
        <div v-if="preferredClass" class="class-preference">{{ tr("单位偏好 · {0} {1}%", preferredClass.label, preferredClass.percent.toFixed(1)) }}</div>
        <PlayerBadges v-if="row" page="overlay" :row="row" in-card />
        <dl>
          <div><dt>ELO</dt><dd>{{ rating(profile?.rating) }}</dd></div>
          <div><dt>{{ tr("等级") }}</dt><dd>{{ profile?.level ?? "–" }}</dd></div>
          <div><dt>{{ tr("胜率") }}</dt><dd>{{ percent(profile?.ranked?.winRate) }}</dd></div>
          <div><dt>{{ tr("损毁比") }}</dt><dd>{{ ratio(profile?.ranked?.killLossRatio) }}</dd></div>
        </dl>
        <p v-if="overview && !profile" role="status">{{ tr("暂无排位资料") }}</p>
        <p v-if="archiveStatus" role="status">{{ archiveStatus }}</p>
        <div v-else-if="overview" class="radars">
          <PlayerRadar read-only :title="tr('作战效能')" :axes="combatAxes" :values="overview.combat" :games="overview.games" :destruction-games="overview.destructionGames" :loss-games="overview.lossGames" :efficiency-games="overview.efficiencyGames" />
          <PlayerRadar read-only :title="tr('单位偏好')" :axes="preferenceAxes" :values="preferences" :games="overview.preference?.games ?? 0" />
          <p v-if="!overview.games && !overview.preference?.games">{{ tr("本地暂无有效排位战报。") }}</p>
          <p v-else-if="Math.min(overview.destructionGames, overview.lossGames, overview.efficiencyGames, overview.preference?.games ?? 0) < 5">{{ tr("部分指标的有效对局不足 5 场。") }}</p>
        </div>
        <div v-if="overview" class="unit-lists">
          <PlayerUnitPreferences compact :sections="sections" />
        </div>
      </div>
    </template>
  </HoverTip>
</template>

<style scoped>
.player-overview { padding:12px 14px; font-variant-numeric:tabular-nums; }
.identity { display:flex; align-items:baseline; gap:10px; }
.identity strong { font-size:1.28em; overflow-wrap:anywhere; line-height:1.3; }
.identity small { flex:none; margin-left:auto; }
.class-preference { margin-top:4px; color:var(--bax-unit-preference); }
small, dt, p { color:var(--bax-muted); }
dl { display:grid; grid-template-columns:repeat(4,minmax(0,1fr)); margin:10px 0 0; gap:5px; }
dt { font-size:.92em; }
dd { margin:0; font-size:1.38em; line-height:1.3; font-weight:600; }
dl > div:first-child dd { color:var(--bax-accent); }
.radars, .unit-lists { display:grid; grid-template-columns:repeat(2,minmax(0,1fr)); column-gap:16px; }
.unit-lists { margin-top:10px; row-gap:8px; }
.radar { margin-top:10px; padding-top:8px; border-top:1px solid var(--bax-border); }
.radar :deep(header) { justify-content:space-between; }
.radar :deep(svg) { height:175px; }
.radar :deep(text) { font-size:calc(14px * var(--bax-font-scale)); }
.radar :deep(tspan) { font-size:calc(13px * var(--bax-font-scale)); fill:var(--bax-soft); }
.radar:nth-child(2) { --bax-data:var(--bax-unit-preference); }
p { margin:8px 0 0; grid-column:1/-1; }
.player-note, .air-hint { white-space:pre-line; overflow-wrap:anywhere; }
.player-note { color:var(--bax-warn); }
/* 窄侧栏内纵向排列雷达图，共用图例，为下方的偏好排行留出空间。 */
@container (max-width:470px) {
  .player-overview { padding:10px 12px; }
  .radars, .unit-lists { grid-template-columns:minmax(0,1fr); }
  .radar { margin-top:6px; padding-top:6px; }
  .radar :deep(svg) { height:155px; }
  .radar:first-child :deep(.legend) { display:none; }
  /* 剩下的这份图例管两张图，实线用中性色，不跟某一张的配色 */
  .radar:last-child :deep(.legend i:not(.base)) { border-top-color:var(--bax-soft); }
}
</style>
