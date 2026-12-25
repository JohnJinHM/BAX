<script lang="ts">
import { shallowRef } from "vue";
import type { TeamFactionChoices } from "../shared/bindings/TeamFactionChoices";

// Keep this match's choices when switching tabs in the main window.
function freshMatch(id: number | null) {
  return {
    id,
    choices: { alpha: null, bravo: null } as TeamFactionChoices,
    relative: { alpha: null, bravo: null } as TeamFactionChoices,
  };
}

const liveManual = shallowRef(freshMatch(null));
</script>

<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { locale, tr } from "../i18n/vue";
import type { TeamFaction } from "../shared/bindings/TeamFaction";
import type { TeamOverview } from "../shared/bindings/TeamOverview";
import { commands, errorText, useSnapshot } from "../shared/engine";
import { combatAxes, overviewSections, preferenceAxes } from "../shared/player-analysis";
import { playerArchiveRevision } from "../shared/player-archive";
import { reportChanged } from "../shared/report-refresh";
import { rating, percent } from "../shared/format";
import PlayerRadar from "../shared/PlayerRadar.vue";
import PlayerUnitPreferences from "./PlayerUnitPreferences.vue";

import type { MatchAnalysis } from "../shared/bindings/MatchAnalysis";
import type { Team } from "../shared/bindings/Team";

const props = defineProps<{ history?: MatchAnalysis; selfTeam?: Team | null }>();
const manual = props.history
  ? shallowRef(freshMatch(null))
  : liveManual;
const sides = ["alpha", "bravo"] as const;
type Side = typeof sides[number];
const choices = ["us", "ru", "mixed"] as const;
const snapshot = useSnapshot();
const current = computed(() => props.history
  ? { ...props.history, rosterKnown: true, selfTeam: props.selfTeam }
  : snapshot.value?.current);
const matchId = computed(() => current.value?.rosterKnown ? current.value.matchId : null);
const archive = computed(() => snapshot.value?.archive);
const roster = computed(() => current.value?.players.filter(
  p => p.id > 0 && (p.team === "alpha" || p.team === "bravo"),
) ?? []);
const rosterKey = computed(() => roster.value.map(p => `${p.team}:${p.id}`).sort().join(","));
const historyRevision = computed(() => [
  archive.value?.contextSeq, archive.value?.resetSeq,
  ...roster.value.map(p => `${p.id}:${playerArchiveRevision(archive.value, p.id)}`).sort(),
].join(","));
const reportRevision = ref(0);
const result = shallowRef<{ id: number; roster: string; choices: TeamFactionChoices; teams: TeamOverview[] }>();
const failure = ref<string>();

watch(() => current.value?.matchId, id => {
  if (id != null && manual.value.id !== id) {
    manual.value = freshMatch(id);
  }
}, { immediate: true, flush: "sync" });

const self = computed(() => current.value?.selfTeam);
const relativeMode = computed(() => !props.history && (!current.value?.rosterKnown ||
  (self.value == null && !!(manual.value.relative.alpha || manual.value.relative.bravo))));
watch([self, relativeMode, () => current.value?.matchId], ([team, pending]) => {
  if (pending || (team !== "alpha" && team !== "bravo")) return;
  const { alpha, bravo } = manual.value.relative;
  if (!alpha && !bravo) return;
  manual.value = {
    ...manual.value,
    choices: team === "alpha" ? { alpha, bravo } : { alpha: bravo, bravo: alpha },
    relative: { alpha: null, bravo: null },
  };
}, { immediate: true, flush: "sync" });

watch(() => archive.value?.reportSeq ?? 0, (_, previous) => {
  const id = matchId.value;
  if (id != null && reportChanged(archive.value, previous, id)) reportRevision.value++;
});

watch([matchId, rosterKey, () => manual.value.choices, historyRevision, reportRevision],
  async ([id, roster, choices], _, onCleanup) => {
    let stale = false;
    onCleanup(() => { stale = true; });
    failure.value = undefined;
    if (id == null) return;
    try {
      const teams = await commands.matchTeamOverview(id, choices, !!props.history);
      if (!stale) result.value = { id, roster, choices, teams };
    } catch (error) {
      if (!stale) {
        result.value = undefined;
        failure.value = errorText(error);
      }
    }
  }, { immediate: true });

const cards = computed(() => {
  const currentResult = result.value?.id === matchId.value && result.value.roster === rosterKey.value
    ? result.value : undefined;
  const order = !relativeMode.value && self.value === "bravo" ? [...sides].reverse() : sides;
  return order.map(side => {
    const ratings = roster.value.flatMap(p => {
      const elo = "profile" in p ? p.profile?.rating : p.oldRating;
      return p.team === side && elo != null ? [elo] : [];
    });
    const stats = relativeMode.value ? undefined : currentResult?.teams.find(team => team.team === side);
    const choice = relativeMode.value ? manual.value.relative[side] : manual.value.choices[side];
    const own = relativeMode.value ? "alpha" : self.value;
    const relation = own === "alpha" || own === "bravo" ? (side === own ? "ally" : "enemy") : "";
    const pendingChoice = currentResult != null && !stats?.factionConfirmed && currentResult.choices[side] !== choice;
    const faction = pendingChoice ? null : stats?.faction;
    const title = side === "alpha" ? tr("A 队") : tr("B 队");
    return {
      averageElo: ratings.length ? ratings.reduce((sum, value) => sum + value, 0) / ratings.length : null,
      side, stats, choice, pendingChoice, faction,
      relation,
      title: relativeMode.value ? (side === "alpha" ? tr("我方") : tr("敌方"))
        : relation === "ally" ? tr("{0}（我方）", title) : relation === "enemy" ? tr("{0}（敌方）", title) : title,
      sections: stats && faction ? overviewSections(stats.deployed, stats.opening, 10)
        .sort((a, b) => Number(b.opening) - Number(a.opening))
        .map(section => section.opening ? { ...section, title: tr("开局阵容"), scope: tr("前 1 分钟") } : section) : [],
      preferenceValues: preferenceAxes.map(axis => stats?.preference?.percents[axis.key] ?? null),
    };
  });
});

function factionLabel(faction: TeamFaction) {
  if (faction === "us") return tr("美军");
  if (faction === "ru") return tr("俄军");
  return tr("混编");
}

function nuclearLabel(chance: number | null) {
  if (chance == null) return tr("样本不足");
  return chance.toLocaleString(locale.value, { style: "percent", maximumFractionDigits: 1 });
}

function chooseFaction(side: Side, faction: TeamFaction | null) {
  const key = relativeMode.value ? "relative" : "choices";
  manual.value = { ...manual.value, [key]: { ...manual.value[key], [side]: faction } };
}
</script>

<template>
  <section class="team-overview" :aria-labelledby="history ? 'history-team-toggle' : 'match-team-overview-title'">
    <p v-if="history" class="hint">{{ tr("基于当前本机档案统计，已排除本场比赛。") }}</p>
    <h3 v-else id="match-team-overview-title">{{ tr("队伍画像") }}</h3>
    <p v-if="failure" class="error" role="status">{{ tr("读取队伍画像失败：{0}", failure) }}</p>
    <div class="team-grid">
      <article v-for="card in cards" :key="card.side" class="team-card" :class="card.relation" :aria-label="card.title">
        <header class="team-head">
          <div>
            <h4>{{ card.title }}</h4>
            <small v-if="card.stats" class="hint">{{ tr("{0} / {1} 名队员有历史样本", card.stats.sampledPlayers, card.stats.rosterSize) }}</small>
          </div>
          <span v-if="card.stats?.factionConfirmed && card.faction" class="confirmed">
            {{ tr("{0} · 战报确认", factionLabel(card.faction)) }}
          </span>
          <div v-else class="faction-control" role="group" :aria-label="tr('{0}阵营', card.title)">
            <button :aria-pressed="!card.choice" @click="chooseFaction(card.side, null)">{{ tr("自动") }}</button>
            <button v-for="choice in choices" :key="choice" :aria-pressed="card.choice === choice"
              @click="chooseFaction(card.side, choice)">{{ factionLabel(choice) }}</button>
          </div>
        </header>
        <p v-if="!card.stats && !failure" class="hint" role="status">{{ relativeMode ? tr("等待正式名单") : tr("正在读取本机战报…") }}</p>
        <template v-if="card.stats">
          <div v-if="card.faction && card.stats.nuclear" class="nuclear" aria-describedby="match-nuclear-estimate-note">
            <span>{{ tr("核挂载出勤概率") }}</span>
            <strong>{{ nuclearLabel(card.stats.nuclear.chance) }}</strong>
            <small class="hint">
              {{ card.stats.nuclear.chance == null
                ? tr("可判定样本 {0} 人场", card.stats.nuclear.observedSamples)
                : tr("{0} / {1} 名队员 · {2} 人场", card.stats.nuclear.players, card.stats.rosterSize, card.stats.nuclear.samples) }}
              <template v-if="card.stats.nuclear.players > 0 && card.stats.nuclear.players < card.stats.rosterSize">
                · {{ tr("部分队员") }}
              </template>
            </small>
          </div>
          <div v-else class="nuclear"><span>{{ tr("核挂载出勤概率") }}</span><strong>–</strong></div>
          <div class="team-summary">
            <div><span>{{ tr("平均 ELO") }}</span><strong>{{ rating(card.averageElo) }}</strong></div>
            <div><span>{{ tr("最近胜率") }}</span><strong>{{ percent(card.stats.recentWinRate) }}</strong></div>
            <small class="hint">{{ tr("胜率按每人近 20 场排位等权平均，排除本场。") }}</small>
          </div>
          <div v-if="card.faction" :id="card.side === 'alpha' ? 'unit-preferences' : undefined" class="team-rankings">
            <PlayerUnitPreferences team :sections="card.sections" />
          </div>
          <p v-else-if="card.stats.rosterSize" class="hint unit-status" role="status">
            {{ card.pendingChoice ? tr("正在更新单位画像…") : tr("等待确认阵营后显示单位画像与核挂载估算。") }}
          </p>
          <div class="team-radars">
            <PlayerRadar team :title="tr('作战效能')" :axes="combatAxes" :values="card.stats.combat"
              :games="card.stats.combatSamples[1]" :destruction-games="card.stats.combatSamples[0]"
              :loss-games="card.stats.combatSamples[2]" :efficiency-games="card.stats.combatSamples[3]" />
            <PlayerRadar v-if="card.faction" team :title="tr('单位偏好')" :axes="preferenceAxes"
              :values="card.preferenceValues" :games="card.stats.preference?.games ?? 0" />
          </div>
        </template>
      </article>
    </div>
    <p v-if="cards.some(card => card.faction && card.stats?.nuclear)" id="match-nuclear-estimate-note" class="hint nuclear-note">
      {{ tr("按队员最近 20 场排位的核挂载出动记录估算，每人至少需 5 场有效样本，假设队员独立出动。") }}
    </p>
  </section>
</template>

<style scoped>
.team-overview { margin-top: 18px; }
.team-overview h3 { margin: 0 0 10px; }
.team-grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 23rem), 1fr)); gap: 12px; }
.team-card { min-width: 0; padding: 12px; border: 1px solid var(--bax-border); border-radius: var(--bax-radius-sm); container-type: inline-size; }
.team-head { display: flex; gap: 8px 12px; align-items: center; justify-content: space-between; flex-wrap: wrap; margin-bottom: 14px; }
.team-head h4 { margin: 0 0 3px; }
.confirmed, .faction-control { color: var(--bax-muted); font-size: calc(12px * var(--bax-font-scale)); }
.faction-control { display: flex; gap: 6px; align-items: center; }
.faction-control { flex-wrap: wrap; }
.faction-control button { padding: 4px 8px; font-size: inherit; }
.faction-control button[aria-pressed="true"] { background: var(--bax-accent); color: var(--bax-on-accent); }
.ally { --side: #27ac60; }
.enemy { --side: #e35050; }
.team-card:is(.ally,.enemy) {
  border-color: color-mix(in srgb, var(--side) 76%, var(--bax-border));
  background: color-mix(in srgb, var(--side) 4%, transparent);
}
.team-summary { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 6px 12px; padding: 10px 0; border-block: 1px solid var(--bax-border); }
.team-summary div { display: flex; flex-wrap: wrap; gap: 3px 9px; align-items: baseline; }
.team-summary small { grid-column: 1 / -1; font-size: calc(12px * var(--bax-font-scale)); }
.team-summary strong, .nuclear strong { font-size: 1.18em; font-variant-numeric: tabular-nums; }
.nuclear { display:flex; align-items:baseline; gap:4px 9px; flex-wrap:wrap; border-top:1px solid var(--bax-border); padding:9px 0 12px; }
.nuclear small { font-size:calc(12px * var(--bax-font-scale)); }
.nuclear-note { margin:8px 0 0; }
.team-radars { margin-top: 14px; display: grid; grid-template-columns: minmax(0, 1fr); gap: 12px; }
.team-rankings { display: grid; gap: 10px; margin-top: 12px; }
.unit-status { margin: 10px 0 0; }
@container (min-width: 30rem) {
  .team-radars { grid-template-columns: repeat(2, minmax(0, 1fr)); }
}
</style>
