<script setup lang="ts">
// 对局进行中的战况。`compact` 是贴在游戏原版计分栏正下方的一行注释：只写原版没有的东西——
// 击杀差、离得星还差多少、占点星何时到手；分数、时间、点位原版计分栏上都有，不重复。
// 阶段末尾的闪烁红字提醒在面板下方的透明区（见 OverlayApp.vue）。
import { computed } from "vue";

import AnimatedNumber from "../shared/AnimatedNumber.vue";
import type { BattleStatus } from "../shared/battle";
import { clock, conquestNote, killNote, phaseLabel } from "../shared/battle-text";

const props = defineProps<{
  status: BattleStatus;
  animations: boolean;
  compact?: boolean;
  draggable?: boolean;
}>();

const drag = computed(() => (props.draggable ? "" : undefined));
const ownNote = computed(() => conquestNote(props.status.own));
const enemyNote = computed(() => conquestNote(props.status.enemy));
const kNote = computed(() => killNote(props.status));
function stars(count: number) { return "★".repeat(count); }
</script>

<template>
  <section class="battle" :class="{ compact, closing: status.alertWindow, stale: status.staleSecs > 0 }" :data-tauri-drag-region="drag">
    <template v-if="compact">
      <div class="note-line" :data-tauri-drag-region="drag">
        <span class="seg" :data-tauri-drag-region="drag" title="本阶段双方击杀值之差。每领先 1000 得一颗击杀星。">
          <span class="k">击杀差</span>
          <AnimatedNumber class="lead num" :class="{ gain: status.killLead > 0, loss: status.killLead < 0 }" :value="status.killLead" signed :enabled="animations" />
          <span v-if="kNote" class="need num">{{ kNote }}</span>
        </span>
        <span v-if="ownNote || enemyNote" class="seg" :data-tauri-drag-region="drag" title="占点分每 200 一颗星，阶段结束时结算：按现在的点位，星数下一次变化还要多久。">
          <span class="k">占点星</span>
          <span v-if="ownNote" class="mine num">己 {{ ownNote }}</span>
          <span v-if="enemyNote" class="enemy num">敌 {{ enemyNote }}</span>
        </span>
        <span v-if="status.staleSecs > 0" class="stale-tag" title="游戏的计分栏被挡住了。占点按规则推算，击杀值是挡住之前的。">计分栏被挡 · 推算</span>
      </div>
    </template>

    <template v-else>
      <div class="battle-head">
        <span class="phase">{{ phaseLabel(status.phase) }}</span>
        <span v-if="status.staleSecs > 0" class="stale-note" title="游戏的计分 HUD 被挡住了。计时和占点分按规则推算，击杀值是挡住之前的。">HUD 被挡 · 推算</span>
        <span class="phase-clock num" title="本阶段剩余时间">{{ clock(status.phaseRemaining) }}</span>
      </div>
      <div class="battle-row" title="本阶段双方击杀值之差。每领先 1000 得一颗击杀星。">
        <span class="label">击杀差</span>
        <AnimatedNumber class="lead" :class="{ gain: status.killLead > 0, loss: status.killLead < 0 }" :value="status.killLead" signed :enabled="animations" />
        <span class="stars"><span class="mine">{{ stars(status.own.killStars) }}</span><span class="enemy">{{ stars(status.enemy.killStars) }}</span></span>
        <span v-if="kNote" class="note num">{{ kNote }}</span>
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
    </template>
  </section>
</template>

<style scoped>
.battle { margin-top: 4px; display: grid; gap: 1px; }
.battle.compact { margin-top: 0; gap: 1px; }

/* ---- 注释行：贴在原版计分栏正下方的一行，居中，两侧给工具按钮留位置 ---- */
.note-line {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  justify-content: center;
  gap: 0 16px;
  min-height: 19px;
  padding: 0 var(--bax-tools-space, 60px);
  line-height: 1.3;
  white-space: nowrap;
}
.seg { display: inline-flex; align-items: baseline; gap: 5px; }
.seg .k { font-size: 11px; color: var(--bax-faint); }
.seg .lead { font-size: 15px; font-weight: 700; color: var(--bax-overlay-value); }
.seg .need { font-size: 12px; font-weight: 600; color: var(--bax-fg); }
.seg .mine, .seg .enemy { font-size: 12px; font-weight: 600; color: var(--tone); }
.stale-tag { font-size: 11px; font-weight: 600; color: var(--bax-warn); }
.battle.stale .seg { opacity: .68; transition: opacity 250ms ease; }

/* ---- 常规窄栏模式 ---- */
.battle-head { display: flex; align-items: baseline; justify-content: space-between; font-size: 11px; color: var(--bax-faint); }
.phase { font-weight: 600; letter-spacing: .04em; }
.stale-note { margin: 0 auto 0 8px; color: var(--bax-warn); }
.battle.stale .battle-row { opacity: .68; transition: opacity 250ms ease; }
.phase-clock { font-size: 13px; font-weight: 600; color: var(--bax-overlay-value); transition: color 250ms ease; }
.battle.closing .phase-clock { color: var(--bax-warn); }
.battle-row { display: flex; align-items: baseline; gap: 6px; min-height: 17px; white-space: nowrap; }
.label { flex: none; width: 3.1em; font-size: 11px; color: var(--bax-faint); }
.lead { font-size: 15px; font-weight: 700; color: var(--bax-overlay-value); }
.lead.gain { color: var(--bax-friend); }
.lead.loss { color: var(--bax-foe); }
.mine { --tone: var(--bax-friend); }
.enemy { --tone: var(--bax-foe); }
.stars { font-size: 10px; letter-spacing: 0.5px; color: var(--tone, var(--bax-warn)); }
.stars .mine, .stars .enemy, .zones .mine, .zones .enemy { color: var(--tone); }
.note { margin-left: auto; font-size: 11px; color: var(--bax-faint); }
.side { display: flex; align-items: baseline; gap: 4px; flex: 1 1 0; min-width: 0; }
.side.enemy { justify-content: flex-end; }
.side .note { margin-left: 0; }
.score { font-size: 14px; font-weight: 600; color: var(--tone); }
.zones { flex: none; font-size: 14px; font-weight: 700; }
.colon { margin: 0 1px; color: var(--bax-faint); }
</style>
