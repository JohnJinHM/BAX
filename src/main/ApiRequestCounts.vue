<script setup lang="ts">
import { ref, watch } from "vue";

import { locale, tr } from "../i18n/vue";
import type { ApiRequestCounts } from "../shared/bindings/ApiRequestCounts";
import { commands } from "../shared/engine";
import { useNow } from "../shared/useNow";

const props = defineProps<{ probing: boolean }>();
const counts = ref<ApiRequestCounts | null>(null);
const failed = ref(false);

watch([useNow(15_000), () => props.probing], async ([, probing], _, onCleanup) => {
  if (probing) return;
  let current = true;
  onCleanup(() => { current = false; });
  try {
    const next = await commands.apiRequestCounts();
    if (current) {
      counts.value = next;
      failed.value = false;
    }
  } catch {
    if (current) {
      counts.value = null;
      failed.value = true;
    }
  }
}, { immediate: true });
</script>

<template>
  <h3 id="api-request-counts-heading">{{ tr("最近 24 小时的 API 请求") }}</h3>
  <dl v-if="counts" class="counts" aria-labelledby="api-request-counts-heading">
    <div>
      <dt>STB</dt>
      <dd class="num">{{ counts.stb.toLocaleString(locale) }}</dd>
    </div>
    <div>
      <dt>BATrace</dt>
      <dd class="num">{{ counts.batrace.toLocaleString(locale) }}</dd>
    </div>
    <div>
      <dt>{{ tr("总计") }}</dt>
      <dd class="num">{{ counts.total.toLocaleString(locale) }}</dd>
    </div>
  </dl>
  <p v-else class="hint" role="status">{{ failed ? tr("请求计数暂不可用") : tr("正在读取…") }}</p>
</template>

<style scoped>
.counts {
  display: flex;
  flex-wrap: wrap;
  gap: calc(8px * var(--bax-density)) calc(24px * var(--bax-density));
  margin: 0 0 calc(16px * var(--bax-density));
}

.counts > div {
  display: flex;
  align-items: baseline;
  gap: calc(8px * var(--bax-density));
}

.counts dd {
  margin: 0;
  font-weight: 600;
}
</style>
