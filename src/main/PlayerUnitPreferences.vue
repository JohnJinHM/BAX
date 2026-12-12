<script setup lang="ts">
import { locale, tr } from "../i18n/vue";
import PreferenceLoadouts from "./PreferenceLoadouts.vue";
import { loadoutCaption, unitName } from "./unit-labels";
import type { unitPreferenceSections } from "../shared/player-analysis";
import UnitIcon from "./UnitIcon.vue";
defineProps<{ sections: ReturnType<typeof unitPreferenceSections>; compact?: boolean; team?: boolean }>();
</script>
<template>
  <section v-for="s in sections" :key="s.title" class="preferences" :class="{ compact, team }">
    <h3>{{ s.title }}</h3>
    <p v-if="!compact" class="hint">{{ tr(
      team ? "{0} · 每名队员最近 20 场 · {1} 人场有效样本 · {2}" : "{0} · 最近 20 场多人对战中 {1} 场有效记录 · {2}",
      s.scope, s.samples, s.opening ? tr("按出场率排序") : tr("按累计出兵价值排序"),
    ) }}</p>
    <ol v-if="s.top.length">
      <li v-for="{unit,games,score,cost,variantKey,configuration,airOptionIds,thumbnail} in s.top" :key="variantKey ?? unit.id">
        <UnitIcon :id="unit.id" :name="unitName(unit.name)" :kind="unit.class" :thumbnail="thumbnail" />
        <span class="model">
          {{ unitName(unit.name) }}
          <small v-if="team && cost != null" class="unit-cost" :title="tr('最常见的单次出兵费用')">{{ tr("{0} 分", cost) }}</small>
          <template v-if="!team">
            <small v-if="variantKey && configuration == null" class="configuration">{{ tr("挂载未知") }}</small>
            <small v-else-if="configuration?.length" class="configuration">{{ configuration.map(option => loadoutCaption(option)).join(tr("、")) }}</small>
          </template>
        </span>
        <div v-if="team && variantKey" class="config">
          <small v-if="variantKey && configuration == null" class="configuration">{{ tr("挂载未知") }}</small>
          <PreferenceLoadouts v-else-if="configuration?.length" :options="configuration"
            :model="unit.id" :air-option-ids="airOptionIds"
            :ground="unit.class !== 'jet' && unit.class !== 'helicopter'" />
          <small v-else>{{ tr("标准配置") }}</small>
        </div>
        <b>{{ s.opening ? Math.round(games/s.samples*100)+"%" : score.toLocaleString(locale)+tr(" 分") }}</b>
        <small v-if="!compact">{{ s.opening ? games+"/"+s.samples+(team ? tr(" 人场") : tr(" 场")) : (team ? "" : tr("占总出兵价值 "))+(score/s.totalScore*100).toFixed(1)+"%" }}</small>
      </li>
    </ol><p v-else-if="compact" class="hint">{{ tr("暂无数据") }}</p>
    <p v-else class="hint">{{ s.opening ? tr("暂无可统计的单位。") : s.samples ? tr("有效对局的出兵价值为零。") : tr("暂无可核对的出兵价值明细。") }}</p>
  </section>
</template>
<style scoped>
h3 {margin-bottom:4px;}p {margin:4px 0 10px;}
ol {list-style:none;display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,105px),1fr));gap:12px;padding:0;margin:0;}
li {display:grid;grid-row:span 4;grid-template-rows:subgrid;row-gap:3px;align-items:end;overflow-wrap:anywhere;font-size:calc(13px * var(--bax-font-scale));}
b,small {font-variant-numeric:tabular-nums;}small {color:var(--bax-muted);}
.configuration { display:block; margin-top:2px; }
.compact { min-width:0; border-top:1px solid var(--bax-border); padding-top:8px; }
.compact h3 { margin:0 0 4px; font-size:1em; }
.compact ol { grid-template-columns:max-content minmax(0,1fr) max-content; gap:2px 6px; }
.compact li { grid-row:auto; grid-column:1/-1; grid-template: auto / subgrid; align-items:center; gap:6px; font-size:inherit; }
.compact li b { white-space:nowrap; }
.compact p { margin:0; color:var(--bax-muted); }
.team { container-type:inline-size; min-width:0; }
.team ol { display:block; }
.team li { grid-row:auto; grid-template-columns:48px minmax(0,1fr) max-content; grid-template-rows:auto auto;
  align-items:center; gap:3px 9px; padding:9px 0; border-top:1px solid var(--bax-border); }
.team li > :first-child { grid-area:1 / 1 / 3 / 2; }
.team .model { grid-area:1 / 2; display:flex; align-items:baseline; gap:6px; min-width:0; font-weight:600; }
.team .config { grid-area:2 / 2; min-width:0; }
.team b, .team li > small { grid-column:3; text-align:right; white-space:nowrap; }
.team b { grid-row:1; }
.team li > small { grid-row:2; }
.team .unit-cost { flex:none; white-space:nowrap; font-weight:400; }
@container (min-width: 430px) {
  .team li { grid-template-columns:48px minmax(156px,1fr) minmax(0,1.25fr) max-content; }
  .team .model { grid-row:1 / 3; }
  .team .config { grid-area:1 / 3 / 3 / 4; }
  .team b, .team li > small { grid-column:4; }
}
</style>
