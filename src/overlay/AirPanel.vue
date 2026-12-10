<script setup lang="ts">
import { tr } from "../i18n/vue";
import AirForecast from "./AirForecast.vue";
import { computed, onUnmounted, ref } from "vue";

import type { AirCard, AirStatus } from "../shared/air";
import { chipState, clock, delayTitle, shortPlane as short } from "../shared/air-timers";

const props = defineProps<{
  air: AirStatus;
  matchKey: string; post: boolean; showOwn: boolean; showForecast: boolean;
  minimized: boolean;
  compact?: boolean;
  draggable?: boolean;
}>();
const emit = defineEmits<{ toggle: [] }>();
const drag = computed(() => (props.draggable ? "" : undefined));

const now = ref(Date.now());
const tick = window.setInterval(() => { now.value = Date.now(); }, 500);
onUnmounted(() => window.clearInterval(tick));

const state = (card: AirCard) => chipState(card.timers, card.copies, now.value);
function waitingTimer(card: AirCard) {
  return card.timers.filter(t => t.readyAt > now.value).sort((a, b) => a.readyAt - b.readyAt)[0] ?? null;
}

function ownTimeLabel(card: AirCard): string | null {
  const s = state(card);
  if (s.nextIn == null) return null;
  const t = waitingTimer(card);
  const uncalibratedReturn = t?.reason === "returned" && !t.calibrated;
  return `${uncalibratedReturn ? "≤" : ""}${clock(s.nextIn)}`;
}

// 只列在等冷却的和刚就绪的。核弹机 CD 为 46 分钟（一局只可能用一次），不展示。
const ownCards = computed(() => !props.showOwn ? [] : props.air.own.filter(c => !c.nuke && (state(c).nextIn != null || state(c).justReady)));
/** 卡组里有战机，但还没学到机名字形：这时认不出在场的是哪架，计时不会自己开始。 */
const needsNames = computed(() => props.showOwn && !props.air.namesKnown && props.air.own.some(c => !c.nuke));

const hasAnything = computed(() => props.showForecast || ownCards.value.length > 0 || needsNames.value);

function ownCardTitle(card: AirCard): string {
  const base = delayTitle(card.name, card, { cost: card.cost, options: card.options });
  const t = waitingTimer(card);
  if (t?.reason === "returned" && !t.calibrated) {
    return tr("{0}\n未校准上限（≤）：打开一次左侧战机页后由 +1 饼图自动校准真实剩余时间", base);
  }
  return t?.calibrated ? tr("{0}\n✓ 已通过战机页冷却饼图校准真实剩余时间", base) : base;
}

</script>

<template>
  <section v-if="hasAnything && (!compact || !minimized)" class="air" :class="{ minimized, compact }" :data-tauri-drag-region="drag">
    <div v-if="!compact" class="air-head" :data-tauri-drag-region="drag">
      <button type="button" class="air-toggle" :title="minimized ? tr('展开空军面板') : tr('收起空军面板')" :aria-expanded="!minimized" @click="emit('toggle')">
        <span class="air-caret" :class="{ open: !minimized }">▸</span>{{ tr("空军") }}
      </button>
      <span v-if="!minimized && needsNames" class="air-hint" :title="tr('首次使用新卡组时打开一次左侧战机页，之后永久缓存')">{{ tr("开一次战机页以缓存字形") }}</span>
    </div>

    <div class="reveal body-reveal" :class="{ visible: !minimized }" :inert="minimized"><div class="reveal-content body" :data-tauri-drag-region="drag">
      <div v-if="ownCards.length || (compact && needsNames)" class="air-line" :data-tauri-drag-region="drag">
        <span class="line-tag mine">{{ tr("己") }}</span>
        <div class="chips" :data-tauri-drag-region="drag">
          <span
            v-for="card in ownCards" :key="card.key" class="chip own"
            :class="[state(card).nextReason, { ready: state(card).justReady, empty: state(card).available === 0, flying: card.airborne > 0 }]"
            :title="ownCardTitle(card)"
          >
            <span class="chip-name">{{ short(card.name) }}</span>
            <span v-if="ownTimeLabel(card) != null" class="chip-time num">{{ ownTimeLabel(card) }}</span>
            <span v-else-if="state(card).justReady" class="chip-ready">{{ tr("就绪") }}</span>
            <span v-if="waitingTimer(card)?.lostHp" class="chip-note num">{{ tr("伤{0}%", waitingTimer(card)!.lostHp) }}</span>
            <span v-if="card.airborne" class="chip-flying">{{ tr("空{0}", card.airborne > 1 ? card.airborne : "") }}</span>
            <span v-if="card.copies > 1" class="chip-note num">{{ state(card).available }}/{{ card.copies }}</span>
            <span class="chip-bar" :style="{ transform: `scaleX(${state(card).progress})` }" />
          </span>
          <span v-if="compact && needsNames" class="air-hint-inline" :title="tr('首次使用该卡组时打开一次左侧战机页，之后永久缓存')">{{ tr("开战机页缓存") }}</span>
        </div>
      </div>

      <AirForecast v-if="showForecast" :match-key="matchKey" :forecast="air.enemy.matchKey === matchKey ? air.enemy : null" :post="post" :key="matchKey" />
    </div></div>
  </section>
</template>

<style scoped>
.air { margin-top: 3px; display: grid; gap: 1px; }
.air.compact { margin-top: 4px; padding-top: 4px; border-top: 1px solid rgb(255 255 255 / 0.09); gap: 3px; }
.air.minimized { gap: 0; }
.air-head { display: flex; align-items: baseline; gap: 6px; min-height: 15px; }
.air-toggle {
  flex: none; display: inline-flex; align-items: baseline; gap: 2px; padding: 0 3px 0 0; border: 0; background: none;
  color: var(--bax-faint); font: inherit; font-size: 10px; font-weight: 600; cursor: pointer;
}
.air-toggle:hover { color: var(--bax-fg); }
.air-caret { display: inline-block; transition: transform 220ms cubic-bezier(.34, 1.4, .64, 1); }
.air-caret.open { transform: rotate(90deg); }
.air-hint { color: var(--bax-faint); font-size: 10px; font-weight: 400; }
.air-hint-inline { font-size: 10px; color: var(--bax-faint); align-self: center; }

.body-reveal { display: grid; grid-template-rows: 0fr; opacity: 0; transition: grid-template-rows 220ms cubic-bezier(.16, 1, .3, 1), opacity 160ms ease; }
.body-reveal.visible { grid-template-rows: 1fr; opacity: 1; }
.body-reveal > .body { min-height: 0; overflow: hidden; display: grid; gap: 2px; }

.air-line { display: flex; align-items: center; gap: 5px; min-width: 0; }
.line-tag {
  flex: none; display: inline-flex; align-items: center; justify-content: center; gap: 2px;
  min-width: 18px; height: 18px; padding: 0 4px; border-radius: 3px;
  font-size: 11px; font-weight: 700; line-height: 1;
}
.line-tag.mine { background: color-mix(in srgb, var(--bax-friend) 18%, transparent); color: var(--bax-friend); }
.line-tag.enemy { background: color-mix(in srgb, var(--bax-foe) 18%, transparent); color: var(--bax-foe); }

.chips { display: flex; flex-wrap: wrap; gap: 3px 4px; min-width: 0; flex: 1; }
.chip {
  position: relative; display: inline-flex; align-items: baseline; gap: 4px; overflow: hidden;
  padding: 2px 6px 3px; border: 1px solid var(--bax-border); border-radius: 4px;
  background: color-mix(in srgb, var(--bax-friend) 10%, transparent); color: var(--bax-fg);
  font-size: 12px; line-height: 1.2; cursor: default; white-space: nowrap;
  transition: background 180ms ease, border-color 180ms ease;
}
.chip.flying { border-color: color-mix(in srgb, var(--bax-friend) 75%, transparent); }
.chip.own .chip-name { font-weight: 700; color: #7cc0ff; }
.chip-time { font-weight: 800; }
.chip.destroyed .chip-time { color: #ff7a6b; }
.chip.returned .chip-time { color: #f7ca45; }
.chip.empty .chip-name { opacity: .55; }
.chip-note { font-size: 10px; color: var(--bax-soft); }
.chip-flying { font-size: 10px; font-weight: 700; color: var(--bax-friend); }
.chip-ready { font-weight: 700; color: var(--bax-friend); animation: air-ready 900ms ease-in-out infinite; }
.chip-bar {
  position: absolute; inset: auto 0 0; height: 2px; transform-origin: left;
  background: var(--bax-friend); opacity: .8; transition: transform 500ms linear;
}

@keyframes air-ready {
  0%, 100% { opacity: 1; }
  50% { opacity: .35; }
}
@media (prefers-reduced-motion: reduce) {
  .chip-ready { animation: none; }
  .air-caret, .body-reveal { transition: none; }
}
</style>
