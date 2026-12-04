<script setup lang="ts">
// 对局进行中的紧凑战况条：`compact` 模式直接覆盖游戏原版顶部计分栏（背景自动 100% 不透明）。
// 阶段末尾的闪烁红字提醒与己方战机就绪浮字移至面板下方的完全透明区渲染（见 OverlayApp.vue）。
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
const ownStarsTotal = computed(() => props.status.own.conquestStars + props.status.own.killStars);
const enemyStarsTotal = computed(() => props.status.enemy.conquestStars + props.status.enemy.killStars);
function stars(count: number) { return "★".repeat(count); }
</script>

<template>
  <section class="battle" :class="{ compact, closing: status.alertWindow, stale: status.staleSecs > 0 }" :data-tauri-drag-region="drag">
    <template v-if="compact">
      <div class="hud-top" :data-tauri-drag-region="drag">
        <div class="hud-side mine" :data-tauri-drag-region="drag" title="己方占点分、本阶段击杀值与当前星数">
          <span class="star-badge mine num" :data-tauri-drag-region="drag">★{{ ownStarsTotal }}</span>
          <span class="metric" :data-tauri-drag-region="drag">
            <span class="k">占</span>
            <AnimatedNumber class="v num" :value="status.own.conquest" :enabled="animations" />
            <span v-if="status.own.conquestStars" class="stars">{{ stars(status.own.conquestStars) }}</span>
            <span v-if="ownNote" class="sub num">{{ ownNote }}</span>
          </span>
          <span class="sep">|</span>
          <span class="metric" :data-tauri-drag-region="drag">
            <span class="k">杀</span>
            <AnimatedNumber class="v num" :value="status.own.destroyed" :enabled="animations" />
            <span v-if="status.own.killStars" class="stars">{{ stars(status.own.killStars) }}</span>
          </span>
        </div>

        <div class="hud-center" :data-tauri-drag-region="drag">
          <span class="phase" :data-tauri-drag-region="drag">{{ phaseLabel(status.phase) }}</span>
          <span class="phase-clock num" :data-tauri-drag-region="drag" title="本阶段剩余时间">{{ clock(status.phaseRemaining) }}</span>
          <span class="total-clock num" :data-tauri-drag-region="drag" title="整场剩余时间">/{{ clock(status.remaining) }}</span>
          <span v-if="status.staleSecs > 0" class="stale-tag" title="原版计分栏被挡住，按规则推算">推算</span>
        </div>

        <div class="hud-side enemy" :data-tauri-drag-region="drag" title="敌方本阶段击杀值、占点分与当前星数">
          <span class="metric" :data-tauri-drag-region="drag">
            <span v-if="status.enemy.killStars" class="stars">{{ stars(status.enemy.killStars) }}</span>
            <AnimatedNumber class="v num" :value="status.enemy.destroyed" :enabled="animations" />
            <span class="k">杀</span>
          </span>
          <span class="sep">|</span>
          <span class="metric" :data-tauri-drag-region="drag">
            <span v-if="enemyNote" class="sub num">{{ enemyNote }}</span>
            <span v-if="status.enemy.conquestStars" class="stars">{{ stars(status.enemy.conquestStars) }}</span>
            <AnimatedNumber class="v num" :value="status.enemy.conquest" :enabled="animations" />
            <span class="k">占</span>
          </span>
          <span class="star-badge enemy num" :data-tauri-drag-region="drag">{{ enemyStarsTotal }}★</span>
        </div>
      </div>

      <div class="hud-mid" :data-tauri-drag-region="drag">
        <div class="mid-lead" :data-tauri-drag-region="drag" title="本阶段双方击杀值之差，每领先 1000 得一颗击杀星">
          <span class="k">击杀差</span>
          <AnimatedNumber class="lead num" :class="{ gain: status.killLead > 0, loss: status.killLead < 0 }" :value="status.killLead" signed :enabled="animations" />
          <span v-if="kNote" class="note num">{{ kNote }}</span>
        </div>

        <div class="mid-zones" :data-tauri-drag-region="drag" title="双方当前占领点位数量">
          <span class="zone-dots mine"><i v-for="i in status.own.zones" :key="'o'+i" class="dot-own" /></span>
          <span class="zones num"><span class="mine">{{ status.own.zones }}</span><span class="colon">:</span><span class="enemy">{{ status.enemy.zones }}</span></span>
          <span class="zone-dots enemy"><i v-for="i in status.enemy.zones" :key="'e'+i" class="dot-enemy" /></span>
        </div>

        <div class="mid-right" :data-tauri-drag-region="drag">
          <span v-if="ownNote || enemyNote" class="trend-note num">
            <span v-if="ownNote" class="mine">己{{ ownNote }}</span>
            <span v-if="enemyNote" class="enemy">敌{{ enemyNote }}</span>
          </span>
        </div>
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

/* ---- 顶部原版 HUD 覆盖模式（零多余空隙，右侧动态避让工具按钮） ---- */
.hud-top {
  display: grid;
  grid-template-columns: 1fr auto 1fr;
  align-items: center;
  gap: 5px;
  min-height: 19px;
  padding-right: var(--bax-tools-space, 60px);
}
.hud-side {
  display: flex;
  align-items: baseline;
  gap: 4px;
  min-width: 0;
  white-space: nowrap;
  font-size: 11px;
  line-height: 1.15;
}
.hud-side.mine { justify-content: flex-start; }
.hud-side.enemy { justify-content: flex-end; }
.star-badge {
  font-size: 10px;
  font-weight: 700;
  padding: 0 3px;
  border-radius: 2px;
  line-height: 1.3;
}
.star-badge.mine { background: color-mix(in srgb, var(--bax-friend) 24%, transparent); color: var(--bax-friend); }
.star-badge.enemy { background: color-mix(in srgb, var(--bax-foe) 24%, transparent); color: var(--bax-foe); }
.metric { display: inline-flex; align-items: baseline; gap: 2px; }
.k { font-size: 10px; color: var(--bax-faint); }
.v { font-size: 12px; font-weight: 700; color: var(--tone); }
.sub { font-size: 10px; color: var(--bax-muted); }
.sep { color: var(--bax-border); font-size: 9px; }

.hud-center {
  display: inline-flex;
  align-items: baseline;
  gap: 3px;
  padding: 0 6px;
  border-radius: 3px;
  background: color-mix(in srgb, var(--bax-surface-2) 85%, transparent);
  white-space: nowrap;
  line-height: 1.25;
}
.hud-center .phase { font-size: 10px; font-weight: 700; color: var(--bax-muted); }
.hud-center .phase-clock { font-size: 13px; font-weight: 700; color: var(--bax-overlay-value); }
.hud-center .total-clock { font-size: 10px; color: var(--bax-faint); }
.stale-tag { font-size: 9px; font-weight: 600; color: var(--bax-warn); }

.hud-mid {
  display: grid;
  grid-template-columns: 1fr auto 1fr;
  align-items: center;
  gap: 5px;
  min-height: 16px;
  padding-top: 1px;
  border-top: 1px solid color-mix(in srgb, var(--bax-border) 50%, transparent);
  line-height: 1.15;
}
.mid-lead { display: flex; align-items: baseline; gap: 4px; min-width: 0; white-space: nowrap; overflow: hidden; }
.mid-lead .lead { font-size: 12px; font-weight: 700; color: var(--bax-overlay-value); }
.mid-lead .lead.gain { color: var(--bax-friend); }
.mid-lead .lead.loss { color: var(--bax-foe); }
.mid-lead .note { margin-left: 1px; font-size: 10px; color: var(--bax-faint); overflow: hidden; text-overflow: ellipsis; }

.mid-zones { display: inline-flex; align-items: center; gap: 3px; white-space: nowrap; }
.zone-dots { display: inline-flex; align-items: center; gap: 2px; }
.dot-own { display: inline-block; width: 5px; height: 5px; background: var(--bax-friend); border-radius: 1px; }
.dot-enemy { display: inline-block; width: 5px; height: 5px; background: var(--bax-foe); transform: rotate(45deg); }
.mid-zones .zones { font-size: 11px; font-weight: 700; }

.mid-right { display: flex; justify-content: flex-end; align-items: baseline; min-width: 0; white-space: nowrap; overflow: hidden; }
.trend-note { display: inline-flex; gap: 6px; font-size: 10px; color: var(--bax-muted); }
.trend-note .mine { color: var(--bax-friend); }
.trend-note .enemy { color: var(--bax-foe); }

/* ---- 常规窄栏模式 ---- */
.battle-head { display: flex; align-items: baseline; justify-content: space-between; font-size: 11px; color: var(--bax-faint); }
.phase { font-weight: 600; letter-spacing: .04em; }
.stale-note { margin: 0 auto 0 8px; color: var(--bax-warn); }
.battle.stale .battle-row,
.battle.stale .hud-top,
.battle.stale .hud-mid { opacity: .68; transition: opacity 250ms ease; }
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
