<script lang="ts">
import type { Team } from "../shared/bindings/Team";
import type { UnitClass } from "../shared/bindings/UnitClass";

export interface ClassBarRow {
  id: number;
  name: string;
  team: Team | null;
  amounts: Partial<Record<UnitClass, number>>;
  note?: string;
}
</script>

<script setup lang="ts">
import { computed, ref } from "vue";
import { compositionGroups, count } from "../shared/format";

const props = defineProps<{
  rows: ClassBarRow[]; teams: Team[]; teamLabel: (team: Team) => string;
  teamColor: (team: Team | null) => string; unit: string; label: string;
}>();
const hidden = ref(new Set<string>());
function toggle(key: string) {
  if (hidden.value.has(key)) hidden.value.delete(key);
  else hidden.value.add(key);
}
const bars = computed(() => props.rows.map(row => {
  const segments = compositionGroups.filter(group => !hidden.value.has(group.key)).map(group => ({
    ...group, value: group.classes.reduce((sum, kind) => sum + (row.amounts[kind] ?? 0), 0),
  })).filter(segment => segment.value > 0);
  return { ...row, segments, total: segments.reduce((sum, s) => sum + s.value, 0) };
}));
const sides = computed(() => [...new Set([...props.teams, ...props.rows.map(row => row.team)])]
  .map(team => ({ team, rows: bars.value.filter(row => row.team === team) }))
  .filter(side => side.rows.length));
const maximum = computed(() => Math.max(0, ...bars.value.map(row => row.total)));
</script>

<template>
  <section class="class-bars" :aria-label="label" :style="{ '--value-width': (count(maximum).length + 5) + 'ch' }">
    <div class="legend" role="group" :aria-label="label + '兵种筛选'">
      <button v-for="group in compositionGroups" :key="group.key" type="button"
        :aria-pressed="!hidden.has(group.key)" @click="toggle(group.key)">
        <i :style="{ background:group.color }" aria-hidden="true" />{{ group.name }}
      </button>
    </div>
    <p v-if="!rows.length">暂无可显示的玩家。</p>
    <template v-else>
      <section v-for="side in sides" :key="side.team ?? 'unknown'">
        <h4 :style="{ borderColor:teamColor(side.team) }">{{ side.team ? teamLabel(side.team) : "队伍未知" }}</h4>
        <div v-for="row in side.rows" :key="row.id" class="bar-row">
          <span class="name" :title="row.name">{{ row.name }}</span>
          <span class="track">
            <span v-for="s in row.segments" :key="s.key" class="segment"
              :style="{ width: (s.value / maximum * 100) + '%', background:s.color }"
              :title="row.name + ' · ' + s.name + '　' + count(s.value) + ' ' + unit"
              :aria-label="s.name + ' ' + count(s.value) + ' ' + unit" />
          </span>
          <span class="value">{{ count(row.total) }} {{ unit }}</span>
          <small v-if="row.note">{{ row.note }}</small>
        </div>
      </section>
      <p>共用刻度 0–{{ count(maximum) }} {{ unit }}</p>
    </template>
  </section>
</template>

<style scoped>
.class-bars { font-variant-numeric:tabular-nums; }
.legend { display:flex; flex-wrap:wrap; gap:4px 12px; margin:8px 0; }
.legend button { display:inline-flex; align-items:center; gap:5px; border:0; background:transparent; padding:4px 0; color:var(--bax-fg); font-size:calc(12px * var(--bax-font-scale)); }
.legend button[aria-pressed=false] { color:var(--bax-muted); text-decoration:line-through; }
.legend i { width:10px; height:10px; }
h4 { border-inline-start:3px solid; padding-inline-start:7px; margin:12px 0 4px; }
.bar-row { display:grid; grid-template-columns:minmax(75px,1fr) minmax(24px,3fr) var(--value-width); gap:0 10px; align-items:center; min-height:28px; }
.name { overflow:hidden; white-space:nowrap; text-overflow:ellipsis; }
.track { height:14px; display:flex; background:var(--bax-surface-2); }
.segment { height:100%; box-shadow:inset -1px 0 var(--bax-surface); }
.value { white-space:nowrap; text-align:right; }
small,p { color:var(--bax-muted); font-size:calc(12px * var(--bax-font-scale)); }
small { grid-column:2 / -1; }
</style>
