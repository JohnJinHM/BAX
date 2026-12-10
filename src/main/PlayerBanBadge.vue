<script setup lang="ts">
import { tr } from "../i18n/vue";
</script>

<template>
  <span class="ban-mark" role="img" :aria-label="tr('已封禁')" :title="tr('已封禁')">{{ tr("封") }}</span>
</template>

<style scoped>
.ban-mark {
  flex: none;
  display: inline-grid;
  place-items: center;
  padding: 0 .25em;
  color: var(--bax-bad);
  background: color-mix(in srgb, currentColor 12%, transparent);
  border: 1px solid color-mix(in srgb, currentColor 65%, transparent);
  border-radius: var(--bax-radius-xs);
  font-size: calc(12px * var(--bax-font-scale));
  font-weight: 700;
  line-height: 1.35;
}
</style>
