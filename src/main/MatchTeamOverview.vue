<script lang="ts">
import { shallowRef } from "vue";
import type { TeamFactionChoices } from "../shared/bindings/TeamFactionChoices";

// Keep this match's choices when switching tabs in the main window.
const liveManual = shallowRef<{ id: number | null; choices: TeamFactionChoices }>({
  id: null,
  choices: { alpha: null, bravo: null },
});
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
import PlayerRadar from "../shared/PlayerRadar.vue";
import PlayerUnitPreferences from "./PlayerUnitPreferences.vue";

import type { MatchAnalysis } from "../shared/bindings/MatchAnalysis";
import type { Team } from "../shared/bindings/Team";

const props = defineProps<{ history?: MatchAnalysis; selfTeam?: Team | null }>();
const manual = props.history
  ? shallowRef<typeof liveManual.value>({ id: null, choices: { alpha: null, bravo: null } })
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

watch(matchId, id => {
  if (id != null && manual.value.id !== id) {
    manual.value = { id, choices: { alpha: null, bravo: null } };
  }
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
  const order = props.history && current.value?.selfTeam === "bravo" ? [...sides].reverse() : sides;
  return order.map(side => {
    const stats = currentResult?.teams.find(team => team.team === side);
    const choice = manual.value.choices[side];
    const pendingChoice = currentResult != null && !stats?.factionConfirmed && currentResult.choices[side] !== choice;
    const faction = pendingChoice ? null : stats?.faction;
    const title = side === "alpha" ? tr("A 队") : tr("B 队");
    return {
      side, stats, choice, pendingChoice, faction,
      title: side === current.value?.selfTeam ? tr("{0}（我方）", title) : title,
      sections: stats && faction ? overviewSections(stats.deployed, stats.opening, 10) : [],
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
  if (chance === 0) return tr("历史未观察到");
  return chance.toLocaleString(locale.value, { style: "percent", maximumFractionDigits: 1 });
}

function chooseFaction(side: Side, event: Event) {
  const value = (event.target as HTMLSelectElement).value;
  const faction = choices.find(choice => choice === value) ?? null;
  manual.value = { id: matchId.value, choices: { ...manual.value.choices, [side]: faction } };
}
</script>

<template>
  <section class="team-overview" :aria-labelledby="history ? 'history-team-toggle' : 'match-team-overview-title'">
    <p v-if="history" class="hint">{{ tr("基于当前本机档案统计，已排除本场比赛。") }}</p>
    <h3 v-else id="match-team-overview-title">{{ tr("队伍画像") }}</h3>
    <p v-if="failure" class="error" role="status">{{ tr("读取队伍画像失败：{0}", failure) }}</p>
    <div class="team-grid">
      <article v-for="card in cards" :key="card.side" class="team-card" :aria-label="card.title">
        <header class="team-head">
          <div>
            <h4>{{ card.title }}</h4>
            <small v-if="card.stats" class="hint">{{ tr("{0} / {1} 名队员有历史样本", card.stats.sampledPlayers, card.stats.rosterSize) }}</small>
          </div>
          <span v-if="card.stats?.factionConfirmed && card.faction" class="confirmed">
            {{ tr("{0} · 战报确认", factionLabel(card.faction)) }}
          </span>
          <label v-else-if="card.stats?.rosterSize" class="faction-control">
            <span>{{ tr("阵营") }}</span>
            <select :aria-label="tr('{0}阵营', card.title)" :value="card.choice ?? ''" @change="chooseFaction(card.side, $event)">
              <option value="">{{ tr("自动") }}</option>
              <option v-for="choice in choices" :key="choice" :value="choice">{{ factionLabel(choice) }}</option>
            </select>
          </label>
        </header>
        <p v-if="!card.stats && !failure" class="hint" role="status">{{ tr("正在读取本机战报…") }}</p>
        <template v-if="card.stats">
          <div v-if="card.faction && card.stats.nuclear" class="nuclear" aria-describedby="match-nuclear-estimate-note">
            <span>{{ tr("核挂载出动估算") }}</span>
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
          <div class="team-radars">
            <PlayerRadar team :title="tr('作战效能')" :axes="combatAxes" :values="card.stats.combat"
              :games="card.stats.combatSamples[1]" :destruction-games="card.stats.combatSamples[0]"
              :loss-games="card.stats.combatSamples[2]" :efficiency-games="card.stats.combatSamples[3]" />
            <PlayerRadar v-if="card.faction" team :title="tr('单位偏好')" :axes="preferenceAxes"
              :values="card.preferenceValues" :games="card.stats.preference?.games ?? 0" />
          </div>
          <div v-if="card.faction" :id="card.side === 'alpha' ? 'unit-preferences' : undefined" class="team-rankings">
            <PlayerUnitPreferences team :sections="card.sections" />
          </div>
          <p v-else-if="card.stats.rosterSize" class="hint unit-status" role="status">
            {{ card.pendingChoice ? tr("正在更新单位画像…") : tr("等待确认阵营后显示单位画像与核挂载估算。") }}
          </p>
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
.faction-control select { max-width: 100%; }
.nuclear { display:flex; align-items:baseline; gap:4px 9px; flex-wrap:wrap; border-top:1px solid var(--bax-border); padding:9px 0 12px; }
.nuclear small { font-size:calc(12px * var(--bax-font-scale)); }
.nuclear-note { margin:8px 0 0; }
.team-radars { display: grid; grid-template-columns: minmax(0, 1fr); gap: 12px; }
.team-rankings { display: grid; gap: 10px; margin-top: 12px; }
.unit-status { margin: 10px 0 0; }
@container (min-width: 30rem) {
  .team-radars { grid-template-columns: repeat(2, minmax(0, 1fr)); }
}
</style>
