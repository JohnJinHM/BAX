<script setup lang="ts">
import { locale, tr } from "../i18n/vue";
import PendingNames from "../shared/PendingNames.vue";
import { rosterGroups, type RosterRow } from "../shared/roster";
import { computed, reactive, ref, watch } from "vue";

import { commands, errorText, useSnapshot } from "../shared/engine";
import {
  mapLabel,
  minutes,
  mmss,
  percent,
  phaseNames,
  rating,
  ratio,
} from "../shared/format";
import { useNow } from "../shared/useNow";
import { openMatch, openPlayer, openPlayerSearch } from "./navigation";
import SpecIcon from "../shared/SpecIcon.vue";
import PlayerBadges from "../shared/PlayerBadges.vue";
import UnitPreferenceBadge from "../shared/UnitPreferenceBadge.vue";
import { usePlayerValues } from "../shared/usePlayerValues";
import { useCurrentReport } from "../shared/useCurrentReport";
import { matchSpecs, rosterSummary, waitingSummary } from "../shared/match-presentation";
import LogDirectory from "./LogDirectory.vue";
import PlayerRatingBadge from "../shared/PlayerRatingBadge.vue";
import { usePlayerRatings } from "../shared/usePlayerRatings";
import { shown } from "../shared/player-display";
import MatchTeamOverview from "./MatchTeamOverview.vue";

const snapshot = useSnapshot();
const now = useNow(1000);
const current = computed(() => snapshot.value?.current ?? null);
const { report, failure: reportFailure } = useCurrentReport(snapshot);
const specsFor = (p: RosterRow) => matchSpecs(p, current.value, report.value);
const message = ref<string | null>(null);
const refreshing = ref(false);
const columns = [
  ["等级", "Lv", "等级"], ["胜率", "WR", "胜率"],
  ["以前同场", "Met", "同场"], ["排位统计", "Stats", "统计"],
] as const;
const expandedPlayers = reactive(new Set<string>());
watch(() => current.value?.matchId, () => expandedPlayers.clear());

function toggleStats(key: string) {
  if (expandedPlayers.has(key)) expandedPlayers.delete(key);
  else expandedPlayers.add(key);
}

const groups = computed(() => rosterGroups(current.value).map(g => ({
  ...g,
  specHeading: current.value?.phase === 'ended' && current.value.mode !== 'custom' && current.value.mode !== 'pve'
    && (!report.value || report.value.mode === 'ranked') && g.key !== 'spectators' ? tr("本局专精") : null,
  title: !current.value?.rosterKnown || g.key === 'spectators' ? tr("{0} · {1} 人", g.title, g.count) : tr("{0} · {1} 人　均分 {2}（{3} 人有分）", g.title, g.count, rating(g.averageValue), g.rated),
})));

const tables = computed(() => {
  if (current.value?.rosterKnown) return groups.value.map(g => ({ key: g.key, title: g.title, specHeading: g.specHeading, groups: [g] }));
  return groups.value.length ? [{ key: 'pending', title: '', specHeading: null, groups: groups.value }] : [];
});

const clockLine = computed(() => {
  const m = current.value;
  if (!m?.clock) return m?.rejoined ? tr("重连进入，没有计时基准，可以在“提醒与计时”里手动校准") : "";
  if (m.phase === "ended") return "";
  const elapsed = now.value - m.clock.startAt;
  return elapsed < 0 ? tr("距开局 {0}", mmss(-elapsed)) : tr("已开局 {0}", mmss(elapsed));
});
const preferences = usePlayerValues(() => shown(snapshot.value, "match", "unitPreference")
  ? groups.value.flatMap(group => group.players.map(p => p.id)) : [], commands.unitPreferences);
const playerRatings = usePlayerRatings("match", () => groups.value.flatMap(group => group.players.map(p => p.id)),
  // 评级用到生涯统计：名单上的资料陆续取回后重算。
  () => current.value?.players.map(p => p.profileFetchedAt ?? 0).join(","));

async function refresh() {
  message.value = null;
  refreshing.value = true;
  try {
    await commands.refreshPlayers();
  } catch (error) {
    message.value = errorText(error);
  } finally {
    refreshing.value = false;
  }
}
</script>

<template>
  <section v-if="current" class="card">
    <div class="row head">
      <h2>{{ tr("比赛 {0}", current.matchId) }}</h2>
      <span class="tag">{{ phaseNames[current.phase] }}</span>
      <span v-if="current.rejoined" class="tag">{{ tr("重连") }}</span>
      <span v-if="current.connection !== 'connected'" class="tag warn">
        {{ current.connection === "reconnecting" ? tr("重连中") : tr("已断开") }}
      </span>
      <span v-if="current.map" class="hint">{{ mapLabel(current.map) }}</span>
      <span class="hint">{{ rosterSummary(current, report) || waitingSummary(current) }}</span>
      <span class="hint">{{ clockLine }}</span>
      <button class="refresh" :disabled="refreshing" @click="refresh">{{ tr("刷新资料") }}</button>
    </div>
    <p v-if="message || reportFailure" class="error">{{ message || reportFailure }}</p>
    <p v-if="current.phase === 'ended'" class="hint">
      <template v-if="report || snapshot?.archive.lastArchived === current.matchId">
        {{ tr("战报已归档：") }}<a href="#" @click.prevent="openMatch(current.matchId)">{{ tr("查看本场战报") }}</a>
      </template>
      <template v-else>{{ tr("比赛已结束。BATrace 收录战报后会自动归档，通常要几分钟：") }}<a href="#" @click.prevent="openMatch(current.matchId)">{{ tr("比赛记录") }}</a></template>
    </p>

    <PendingNames :match="current" />
    <div v-for="table in tables" :key="table.key" class="group">
      <h3 v-if="table.title">{{ table.title }}</h3>
      <div class="roster-table"><table :class="{ 'has-specs': table.specHeading }">
        <colgroup>
          <col />
          <col class="c-specs" />
          <col class="c-elo" />
          <col class="c-level" />
          <col class="c-rate" />
          <col class="c-met" />
          <col class="c-action" />
        </colgroup>
        <thead>
          <tr>
            <th class="left" :colspan="table.specHeading ? 1 : 2">{{ tr("玩家") }}</th>
            <th v-if="table.specHeading" class="spec-heading">{{ table.specHeading }}</th>
            <th>ELO</th>
            <th v-for="[full, en, zh] in columns" :key="full" :title="tr(full)" :aria-label="tr(full)">
              <span class="long">{{ tr(full) }}</span>
              <span class="short">{{ locale === "en" ? en : zh }}</span>
            </th>
          </tr>
        </thead>
        <tbody v-for="group in table.groups" :key="group.key">
          <tr v-if="!current.rosterKnown"><th class="pending-group" colspan="7" scope="rowgroup">{{ group.title }}</th></tr>
          <template v-for="p in group.players" :key="p.key">
            <tr :class="{ self: p.isSelf }">
              <td class="left" :colspan="group.specHeading ? 1 : 2">
                <div class="name-line">
                  <a class="name" href="#" :title="tr('打开玩家档案')" @click.prevent="openPlayer(p.id)">{{ p.name }}</a>
                  <UnitPreferenceBadge :preference="preferences[p.id]" />
                  <PlayerBadges page="match" :row="p" />
                  <PlayerRatingBadge :rating="playerRatings[p.id]" />
                </div>
                <div v-if="p.logName && p.logName !== p.name" class="hint">{{ p.logName }}</div>
                <div v-if="p.note" class="note" :title="p.note">✎ {{ p.note }}</div>
              </td>
              <td v-if="group.specHeading"><span class="specs"><SpecIcon v-for="spec in specsFor(p)" :key="spec.ids[0]" :id="spec.ids[0]!" :label="spec.name" /><span v-if="!specsFor(p).length" class="hint" :title="current.phase === 'ended' && p.team !== 'spectators' ? (report ? tr('本场战报尚不能确定专精组合') : tr('等待本场战报')) : ''">–</span></span></td>
              <td class="num strong">{{ rating(p.profile?.rating) }}</td>
              <td class="num">{{ p.displayLevel ?? '–' }}</td>
              <td class="num">{{ percent(p.profile?.ranked?.winRate) }}</td>
              <td class="num">
                {{ locale === "en" ? p.encounters.total : tr("{0} 次", p.encounters.total) }}
                <div v-if="p.encounters.total" class="hint">{{ tr("友 {0} / 敌 {1}", p.encounters.asTeammate, p.encounters.asOpponent) }}</div>
              </td>
              <td>
                <button class="stats-toggle" :aria-label="tr('{0} {1} 的排位统计', expandedPlayers.has(p.key) ? tr('收起') : tr('展开'), p.name)"
                  :aria-expanded="expandedPlayers.has(p.key)" :aria-controls="expandedPlayers.has(p.key) ? `stats-${p.key}` : undefined"
                  @click="toggleStats(p.key)">
                  <span class="long">{{ expandedPlayers.has(p.key) ? tr("收起") : tr("展开") }}</span>
                  <span class="short" aria-hidden="true">{{ expandedPlayers.has(p.key) ? "−" : "+" }}</span>
                </button>
              </td>
            </tr>
            <tr v-if="expandedPlayers.has(p.key)" :id="`stats-${p.key}`">
              <td colspan="7" class="details">
                <dl>
                  <div><dt>{{ tr("排名") }}</dt><dd>{{ p.profile?.rank ?? '–' }}</dd></div>
                  <div><dt>{{ tr("排位场次") }}</dt><dd>{{ p.profile?.ratingGames ?? '–' }}</dd></div>
                  <div><dt>{{ tr("离场") }}</dt><dd>{{ p.profile?.ranked?.leaves ?? '–' }}</dd></div>
                  <div><dt>{{ tr("损毁比") }}</dt><dd>{{ ratio(p.profile?.ranked?.killLossRatio) }}</dd></div>
                  <div><dt>{{ tr("价值比") }}</dt><dd>{{ ratio(p.profile?.ranked?.costRatio) }}</dd></div>
                  <div><dt>{{ tr("场均时长") }}</dt><dd>{{ minutes(p.profile?.ranked?.averageMinutes) }}</dd></div>
                </dl>
              </td>
            </tr>
          </template>
        </tbody>
      </table></div>
    </div>
    <p v-if="expandedPlayers.size" class="hint">{{ tr("损毁比与价值比均为排位累计击毁 ÷ 损失，分别按数量和价值计算。") }}</p>
    <MatchTeamOverview v-if="current.rosterKnown" />
  </section>
  <section v-else class="card">
    <h2>{{ tr("当前对局") }}</h2>
    <template v-if="snapshot">
      <p>{{ tr("等待进入对局") }}</p>
      <button class="player-search" @click="openPlayerSearch">{{ tr("在 BATrace 搜索玩家") }}</button>
    </template>
    <LogDirectory />
  </section>
</template>

<style scoped>
.player-search { margin-bottom: 12px; }
.head h2 {
  margin: 0;
}
.roster-table { container-type: inline-size; font-size: calc(13px * var(--bax-font-scale)); overflow-x: auto; scrollbar-color: var(--bax-faint) var(--bax-surface); }
.c-elo, .c-rate { width: 4.8em; }
.c-level { width: 3.8em; }
.c-specs { width: 16%; }
.c-action { width: 5.4em; }
.pending-group { text-align:left; color:var(--bax-muted); font-weight:500; background:var(--bax-surface-2); }
.spec-heading { text-align: center; }
.specs { display: flex; align-items: center; justify-content: center; gap: 4px; flex-wrap: wrap; }
.stats-toggle { padding: 3px 6px; }
.details { text-align: left; background: var(--bax-surface-2); }
.details dl { display: grid; grid-template-columns: repeat(auto-fit, minmax(7em, 1fr)); gap: 8px; margin: 4px 0 8px; }
.details dt { color: var(--bax-muted); }
.details dd { margin: 2px 0; font-variant-numeric: tabular-nums; }
.hint a { color: var(--bax-link); text-underline-offset: 3px; }

.tag {
  padding: 1px 8px;
  border-radius: var(--bax-radius-xs);
  background: var(--bax-surface-2);
  font-size: calc(12px * var(--bax-font-scale));
}

.tag.warn {
  color: var(--bax-warn);
}

.refresh {
  margin-left: auto;
}

/* 为数值列保留宽度，在窄窗口内横向滚动。 */
table {
  width: 100%;
  min-width: 38em;
  table-layout: fixed;
  border-collapse: collapse;
  font-size: calc(13px * var(--bax-font-scale));
}

.c-met {
  width: 17%;
}

.name-line { display: flex; flex-wrap: wrap; align-items: center; gap: 2px 5px; }
td.left .name {
  min-width: 0;
  white-space: nowrap;
  display: block;
  overflow: hidden;
  text-overflow: ellipsis;
  color: inherit;
  text-decoration: none;
}

td.left .name:hover {
  color: var(--bax-accent-text);
  text-decoration: underline;
}

.note {
  font-size: calc(12px * var(--bax-font-scale));
  color: var(--bax-warn);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

th,
td {
  padding: calc(5px * var(--bax-density)) 8px;
  text-align: right;
  overflow-wrap: anywhere;
  border-bottom: 1px solid var(--bax-border);
}

th {
  font-weight: 500;
  color: var(--bax-muted);
  font-size: calc(12px * var(--bax-font-scale));
}

.left {
  text-align: left;
}

td.left {
  white-space: normal;
}

tr.self {
  background: var(--bax-self-bg);
}

tr.self > td:first-child {
  box-shadow: inset 2px 0 0 var(--bax-self-edge);
}

.strong {
  font-weight: 600;
}

.c-action:lang(en) { width: 7.25em; }
.c-rate:lang(en) { width: 5.75em; }
thead:lang(en) th, .stats-toggle:lang(en) { overflow-wrap: normal; }
.stats-toggle { white-space: nowrap; }
.short { display: none; }
@container (max-width: 38em) {
  table { min-width: 27em; }
  table.has-specs { min-width: 28em; }
  .long { display: none; }
  .short { display: inline; }
  .c-specs { width: 12%; }
  .c-elo, .c-rate:lang(en), .c-rate { width: 3.55em; }
  .c-level { width: 3em; }
  .c-met { width: 5.6em; }
  .c-action, .c-action:lang(en) { width: 3.8em; }
  th, td { padding-inline: 3px; }
  .stats-toggle { min-width: 2em; min-height: 1.9em; }
}
</style>
