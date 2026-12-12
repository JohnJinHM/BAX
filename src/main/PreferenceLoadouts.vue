<script setup lang="ts">
import { computed, ref } from "vue";
import { tr } from "../i18n/vue";
import { loadoutCaption } from "./unit-labels";
import { preferenceLoadouts } from "./preference-loadouts";

const props = defineProps<{ options: string[]; ground: boolean; model?: number; airOptionIds?: (number | null)[] }>();
const rows = computed(() => preferenceLoadouts(props.options, props.ground, props.model, props.airOptionIds));
const expanded = ref(false);
</script>

<template>
  <div class="kit">
    <div class="items">
      <div v-for="(item, i) in expanded ? rows : rows.slice(0, 2)" :key="i" class="item"
        :title="item.sources.map(source => loadoutCaption(source)).join('\n')">
        <template v-if="item.count != null">
          <i v-if="item.slot != null" aria-hidden="true" :class="{ flip: item.flip }" :style="{ maskPosition: '0 ' + (-12 * Number(item.slot)) + 'px' }" />
          <span class="count">{{ item.count }}×</span>
          <span class="name">{{ item.name }}</span>
        </template>
        <span v-else>{{ item.name }}</span>
      </div>
    </div>
    <button v-if="rows.length > 2" type="button" :aria-expanded="expanded"
      :title="options.map(source => loadoutCaption(source)).join('\n')" @click="expanded = !expanded">
      {{ expanded ? tr("收起") : "+" + (rows.length - 2) }}
    </button>
  </div>
</template>

<style scoped>
.kit, .item { display:flex; align-items:center; gap:5px; min-width:0; }
.items { display:grid; gap:2px; min-width:0; }
.item { text-wrap:pretty; font-size:calc(12px * var(--bax-font-scale)); line-height:1.35; overflow-wrap:anywhere; }
.item i { flex:none; width:28px; height:12px; background:currentColor;
  mask:url("/ui-icons/air/forecast-loadouts.png") no-repeat; mask-size:28px auto; }
.flip { transform:scaleX(-1); }
.count { min-width:3ch; text-align:right; color:var(--bax-muted); font-variant-numeric:tabular-nums; white-space:nowrap; }
.name { min-width:0; }
button { padding:2px 5px; min-width:26px; font-size:calc(11px * var(--bax-font-scale)); color:var(--bax-accent-text); white-space:nowrap; }
</style>
