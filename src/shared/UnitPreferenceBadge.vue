<script setup lang="ts">
import { computed } from "vue";
import type { UnitPreference } from "./bindings/UnitPreference";
import type { UnitClass } from "./bindings/UnitClass";
import { unitClassNames } from "./format";
import HoverTip from "./HoverTip.vue";

const props = defineProps<{ preference?: UnitPreference }>();
const symbols: Partial<Record<UnitClass, string>> = {
  recon: "侦", infantry: "步", ifv: "战", tank: "装", artillery: "炮", airDefense: "防", helicopter: "直", jet: "空",
};
const badge = computed(() => {
  const p = props.preference;
  if (!p || !symbols[p.class]) return null;
  return {
    key: "unitPreference", symbol: symbols[p.class], title: "单位偏好 · " + unitClassNames[p.class],
    detail: `在 ${p.games} 场有效排位中，${unitClassNames[p.class]}的场均出兵次数占比最高（${p.percent.toFixed(1)}%）。`,
  };
});
</script>
<template>
  <HoverTip v-if="badge" v-slot="{ trigger }" :items="[badge]">
    <span class="unit-preference" :aria-label="badge.title" v-bind="trigger(badge.key)">{{ badge.symbol }}</span>
  </HoverTip>
</template>
<style scoped>
.unit-preference { display: inline-grid; place-items: center; flex: none; width: 1.45em; height: 1.45em;
  color: var(--bax-unit-preference); border: 1px solid currentColor; border-radius: 3px; font-size: .86em; line-height: 1;
  background: color-mix(in srgb, var(--bax-unit-preference) 10%, var(--bax-surface)); cursor: help; }
</style>
