<script setup lang="ts">
import { computed, ref, useId, watch } from "vue";
import { tr } from "../i18n/vue";
import type { ReplayTheme, SmokeSource } from "../replay/theme";

const props = defineProps<{ match: number; theme: ReplayTheme }>();
const emit = defineEmits<{ change: [colors: ReplayTheme["smoke"]] }>();
const id = useId();
const sources = ["shell", "vehicle"] as const;
const colors = ref({ ...props.theme.smoke });
const key = computed(() => `bax.replay.smoke.${props.theme.id}.${props.match}`);
const changed = computed(() => sources.some(s => colors.value[s] !== props.theme.smoke[s]));
watch(key, () => {
  const next = { ...props.theme.smoke };
  try {
    const saved = JSON.parse(localStorage.getItem(key.value) ?? "{}");
    for (const source of sources) {
      const color = saved?.[source];
      if (typeof color === "string" && /^#[0-9a-f]{6}$/i.test(color)) next[source] = color;
    }
  } catch { /* use theme colors when storage is unavailable */ }
  colors.value = next;
  emit("change", next);
}, { immediate: true });
function save(source?: SmokeSource, event?: Event) {
  const next = source && event ? { ...colors.value, [source]: (event.target as HTMLInputElement).value } : { ...props.theme.smoke };
  colors.value = next;
  try {
    if (changed.value) localStorage.setItem(key.value, JSON.stringify(next));
    else localStorage.removeItem(key.value);
  } catch { /* edits still apply for this session */ }
  emit("change", next);
}
</script>

<template>
  <button class="smoke-trigger" type="button" :popovertarget="id">{{ tr("烟幕配色") }}</button>
  <section :id="id" class="smoke-palette" popover="auto" :aria-label="tr('烟幕配色')">
    <label v-for="source in sources" :key="source">
      <input type="color" :value="colors[source]" @change="save(source, $event)">
      {{ source === "shell" ? tr("炮弹烟幕") : tr("载具烟幕") }}
    </label>
    <button type="button" :disabled="!changed" @click="save()">{{ tr("恢复默认配色") }}</button>
  </section>
</template>

<style scoped>
.smoke-trigger, .smoke-palette {
  color: var(--rv-hud-fg); background: var(--rv-hud); border: 1px solid var(--rv-hud-line);
  border-radius: var(--rv-radius); font-size: calc(12px * var(--bax-font-scale)); pointer-events: auto;
}
.smoke-trigger { anchor-name: --bax-smoke-colors; flex: none; padding: 4px 7px; }
.smoke-palette {
  position: fixed; position-anchor: --bax-smoke-colors; inset: auto; bottom: anchor(top); left: anchor(left);
  margin: 0 0 5px; padding: 10px;
}
.smoke-palette label { display: flex; align-items: center; gap: 8px; margin-bottom: 6px; }
.smoke-palette input { width: 32px; height: 24px; cursor: pointer; }
</style>
