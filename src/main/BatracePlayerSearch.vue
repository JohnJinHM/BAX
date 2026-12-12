<script setup lang="ts">
import { tr } from "../i18n/vue";
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import type { PlayerSearchHit } from "../shared/bindings/PlayerSearchHit";
import type { PlayerSearchResponse } from "../shared/bindings/PlayerSearchResponse";
import type { BadgeProfile } from "../shared/bindings/BadgeProfile";
import { commands, errorText, useSnapshot } from "../shared/engine";
import { shown } from "../shared/player-display";
import { archiveBadges } from "../shared/roster";
import PlayerBadges from "../shared/PlayerBadges.vue";
import UnitPreferenceBadge from "../shared/UnitPreferenceBadge.vue";
import SidebarIdentity from "./SidebarIdentity.vue";
import PlayerBanBadge from "./PlayerBanBadge.vue";
import PlayerRatingBadge from "../shared/PlayerRatingBadge.vue";
import { usePlayerRatings } from "../shared/usePlayerRatings";
import { usePlayerValues } from "../shared/usePlayerValues";

const props = defineProps<{ remembered: ReadonlySet<number>; initialQuery: string; selected: number | null; profileRevision: number }>();
const emit = defineEmits<{ select: [hit: PlayerSearchHit] }>();
const field = ref<HTMLInputElement | null>(null);
const query = ref(props.initialQuery);
const term = computed(() => query.value.trim());
const result = ref<PlayerSearchResponse | null>(null);
const snapshot = useSnapshot();
const preferences = usePlayerValues(() => shown(snapshot.value, "sidebar", "unitPreference")
  ? result.value?.players.map(hit => hit.id) ?? [] : [], commands.unitPreferences);
// 搜索结果里已有本地资料或已查询过的玩家带上评级；选中一名玩家会查询并重算他的评级。
const playerRatings = usePlayerRatings("sidebar", () => result.value?.players.map(hit => hit.id) ?? [],
  () => props.profileRevision);
const profiles = ref<Record<number, BadgeProfile>>({});
const profileError = ref("");
watch([result, () => props.profileRevision], async ([rows], _, cleanup) => {
  let current = true;
  cleanup(() => { current = false; });
  profileError.value = "";
  if (!rows?.players.length) { profiles.value = {}; return; }
  try {
    const next = await commands.cachedBadgeProfiles(rows.players.map(p => p.id));
    if (current) profiles.value = next;
  } catch (error) {
    if (current) profileError.value = tr("读取本地标签失败：") + errorText(error);
  }
});
const failure = ref("");
const busy = ref(false);
let sequence = 0;

watch(term, () => {
  ++sequence;
  result.value = null;
  failure.value = "";
  busy.value = false;
}, { flush: "sync" });
onMounted(() => field.value?.focus());
onBeforeUnmount(() => { ++sequence; });

async function search() {
  if (!term.value || busy.value) return;
  const ticket = ++sequence;
  busy.value = true;
  result.value = null;
  failure.value = "";
  try {
    const response = await commands.searchBatracePlayers(term.value);
    if (ticket === sequence) result.value = response;
  } catch (error) {
    if (ticket === sequence) failure.value = errorText(error);
  } finally {
    if (ticket === sequence) busy.value = false;
  }
}
</script>

<template>
  <form class="search-form" role="search" :aria-label="tr('BATrace 玩家搜索')" @submit.prevent="search">
    <input ref="field" v-model="query" type="search" :aria-label="tr('昵称、玩家 ID 或 Steam64')" :placeholder="tr('昵称、玩家 ID 或 Steam64')" />
    <button :disabled="!term || busy">{{ tr("搜索") }}</button>
  </form>
  <p v-if="failure" class="error" role="alert">{{ tr("BATrace 查询失败：{0}", failure) }}</p>
  <p v-else-if="busy || result" class="hint" role="status">
    <template v-if="busy">{{ tr("正在搜索 BATrace…") }}</template>
    <template v-else-if="result?.players.length">{{ tr("已显示 {0} 人{1}", result.players.length, result.count > result.players.length ? tr("，共 {0} 人", result.count) : '') }}</template>
    <template v-else>{{ tr("BATrace 没有找到匹配的玩家。") }}</template>
  </p>
  <p v-if="profileError" class="error" role="alert">{{ profileError }}</p>
  <ul v-if="result?.players.length" :aria-label="tr('BATrace 搜索结果')">
    <li v-for="hit in result.players" :key="hit.id">
      <div class="result" :class="{ selected: selected === hit.id, teammate: remembered.has(hit.id) }" @click="emit('select', hit)">
        <SidebarIdentity>
          <template #name><button type="button" class="nickname" :class="{ 'banned-nickname': profiles[hit.id]?.rank === -1 && hit.name }" :title="hit.name || `ID ${hit.id}`" :aria-pressed="selected === hit.id" @click.stop="emit('select', hit)">{{ hit.name || `ID ${hit.id}` }}</button></template>
          <template #value><small v-if="hit.level != null" class="hint">{{ tr("等级 {0}", hit.level) }}</small></template>
          <PlayerBanBadge v-if="profiles[hit.id]?.rank === -1" />
          <PlayerRatingBadge :rating="playerRatings[hit.id]" />
          <UnitPreferenceBadge :preference="preferences[hit.id]" />
          <PlayerBadges page="sidebar" :row="archiveBadges(hit.id, snapshot?.current, profiles[hit.id], profiles[hit.id]?.traceCount)" />
        </SidebarIdentity>
        <small class="hint">ID {{ hit.id }}</small>
        <small v-if="hit.steam_id" class="hint">Steam64 {{ hit.steam_id }}</small>
      </div>
    </li>
  </ul>
</template>

<style scoped>
.search-form { display: grid; grid-template-columns: minmax(0, 1fr) auto; gap: 6px; }
.search-form input { min-width: 0; }
ul { list-style: none; margin: 0; padding: 0; }
.result { width: 100%; display: grid; gap: 2px; padding: 7px 8px; background: transparent; border: 0; text-align: left; overflow-wrap: anywhere; }
.result.teammate { background: color-mix(in srgb, var(--bax-good) 7%, transparent); }
.result:hover { background: var(--bax-surface-2); }
.result.selected { background: var(--bax-selected-bg); }
@container style(--bax-panel-finish: glass) {
  .result.selected { box-shadow: inset 0 0 0 2px var(--bax-selected-edge); }
}
.result { cursor: pointer; }
.nickname { padding: 0; border: 0; background: transparent; color: inherit; font: inherit; font-weight: 600; text-align: left; overflow-wrap: anywhere; min-width: 0; }
</style>
