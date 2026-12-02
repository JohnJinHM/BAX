<script setup lang="ts">
// 对局进行中显示在名单下方的战况：击杀差、占点分走势，阶段结束前两分钟的提示。
import { computed } from "vue";

import AnimatedNumber from "../shared/AnimatedNumber.vue";
import type { BattleStatus } from "../shared/battle";
import { alertText, clock, conquestNote, killNote, phaseLabel } from "../shared/battle-text";

const props = defineProps<{ status: BattleStatus; animations: boolean }>();
const ownNote = computed(() => conquestNote(props.status.own));
const enemyNote = computed(() => conquestNote(props.status.enemy));
function stars(count: number) { return "★".repeat(count); }
</script>

<template>
  <section class="battle" :class="{ closing: status.alertWindow }">
    <div class="battle-head">
      <span class="phase">{{ phaseLabel(status.phase) }}</span>
      <span class="phase-clock num" :title="'本阶段剩余时间'">{{ clock(status.phaseRemaining) }}</span>
    </div>
    <div class="battle-row" title="本阶段双方击杀值之差。每领先 1000 得一颗击杀星。">
      <span class="label">击杀差</span>
      <AnimatedNumber class="lead" :class="{ gain: status.killLead > 0, loss: status.killLead < 0 }" :value="status.killLead" signed :enabled="animations" />
      <span class="stars"><span class="mine">{{ stars(status.own.killStars) }}</span><span class="enemy">{{ stars(status.enemy.killStars) }}</span></span>
      <span class="note num">{{ killNote(status) }}</span>
    </div>
    <div class="battle-row" title="双方占点分与占领的点数。占点分每 200 一颗星，阶段结束时结算。">
      <span class="label">占点</span>
      <span class="side mine">
        <AnimatedNumber class="score" :value="status.own.conquest" :enabled="animations" />
        <span class="stars">{{ stars(status.own.conquestStars) }}</span>
        <span v-if="ownNote" class="note num">{{ ownNote }}</span>
      </span>
      <span class="zones num"><span class="mine">{{ status.own.zones }}</span><span class="colon">:</span><span class="enemy">{{ status.enemy.zones }}</span></span>
      <span class="side enemy">
        <span v-if="enemyNote" class="note num">{{ enemyNote }}</span>
        <span class="stars">{{ stars(status.enemy.conquestStars) }}</span>
        <AnimatedNumber class="score" :value="status.enemy.conquest" :enabled="animations" />
      </span>
    </div>
    <TransitionGroup name="alert" tag="div" class="alerts" :class="{ any: status.alerts.length > 0 }">
      <span v-for="alert in status.alerts" :key="alert" class="alert">{{ alertText[alert] }}</span>
    </TransitionGroup>
  </section>
</template>

<style scoped>
.battle { margin-top: 8px; display: grid; gap: 3px; }
.battle-head { display: flex; align-items: baseline; justify-content: space-between; font-size: 11px; color: var(--bax-faint); }
.phase { font-weight: 600; letter-spacing: .04em; }
.phase-clock { font-size: 13px; font-weight: 600; color: var(--bax-overlay-value); transition: color 300ms ease; }
.battle.closing .phase-clock { color: var(--bax-warn); }
.battle-row { display: flex; align-items: baseline; gap: 8px; min-height: 20px; white-space: nowrap; }
.label { flex: none; width: 3.2em; font-size: 11px; color: var(--bax-faint); }
.lead { font-size: 17px; font-weight: 700; color: var(--bax-overlay-value); }
.lead.gain { color: var(--bax-friend); }
.lead.loss { color: var(--bax-foe); }
.mine { --tone: var(--bax-friend); }
.enemy { --tone: var(--bax-foe); }
.stars { font-size: 11px; letter-spacing: 1px; color: var(--tone, var(--bax-warn)); }
.stars .mine, .stars .enemy, .zones .mine, .zones .enemy { color: var(--tone); }
.note { margin-left: auto; font-size: 11px; color: var(--bax-faint); }
.side { display: flex; align-items: baseline; gap: 5px; flex: 1 1 0; min-width: 0; }
.side.enemy { justify-content: flex-end; }
.side .note { margin-left: 0; }
.score { font-size: 15px; font-weight: 600; color: var(--tone); }
.zones { flex: none; font-size: 15px; font-weight: 700; }
.colon { margin: 0 2px; color: var(--bax-faint); }

.alerts { display: flex; flex-wrap: wrap; gap: 4px 12px; justify-content: center; min-height: 0; }
.alerts.any { padding-top: 3px; }
.alert { font-size: 15px; font-weight: 700; color: var(--bax-foe); text-shadow: 0 0 8px color-mix(in srgb, var(--bax-foe) 55%, transparent); animation: battle-flash 900ms ease-in-out infinite; }
@keyframes battle-flash {
  0%, 100% { opacity: 1; }
  50% { opacity: .28; }
}
.alert-enter-active, .alert-leave-active { transition: opacity 260ms ease, transform 260ms cubic-bezier(.16, 1, .3, 1); }
.alert-enter-from, .alert-leave-to { opacity: 0; transform: translateY(-6px); }
.alert-leave-active { animation: none; position: absolute; }
@media (prefers-reduced-motion: reduce) {
  .alert { animation: none; }
}
</style>
