<script setup lang="ts">
// 空军下拉面板：己方卡组战机 + 敌方固定翼多信号追踪。
// - 收起态纯安静（不展示冗余摘要或红点）；
// - 己方未校准的存活返场诚实标为 `≤上限`，被战机页饼图校准后显示精确秒数；
// - 敌方推断项带 `?` 和 CD 区间，且每条敌机计时支持点 `×` 删除误报并降低该造价本局权重。
import { computed, onUnmounted, ref } from "vue";

import type { AirCard, AirStatus, EnemyNukeSuspect, EnemyThreat, EnemyTimer } from "../shared/air";
import { chipState, clock, delayTitle, READY_LINGER_MS } from "../shared/air-timers";

const props = defineProps<{
  air: AirStatus;
  minimized: boolean;
  playerNames?: Record<number, string>;
  compact?: boolean;
  draggable?: boolean;
}>();
const emit = defineEmits<{ toggle: []; dismiss: [key: string] }>();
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

// 核弹机 CD 为 46 分钟（一局只可能用一次），己方不展示核弹机冷却条。
const ownCards = computed(() => props.air.own.filter(c => !c.nuke));

const enemyTimers = computed(() =>
  props.air.enemy.timers
    .filter(t => Math.max(t.readyAt, t.readyAtMax) + READY_LINGER_MS > now.value)
    .sort((a, b) => a.readyAt - b.readyAt),
);

const enemyNukeSuspects = computed(() => props.air.enemy.nukeSuspects ?? []);

const enemyThreatsIdle = computed(() => {
  const activeIds = new Set(enemyTimers.value.map(t => t.unitId));
  return props.air.enemy.threats.filter(t => !t.nuke && !activeIds.has(t.unitId)).slice(0, props.compact ? 4 : 3);
});

const hasEnemyBlock = computed(() =>
  enemyTimers.value.length > 0
  || enemyNukeSuspects.value.length > 0
  || props.air.enemy.threats.length > 0
  || props.air.enemy.spotted > 0
  || props.air.enemy.intelReports > 0,
);

const hasAnything = computed(() => ownCards.value.length > 0 || hasEnemyBlock.value);

function suspectLabel(s: EnemyNukeSuspect): string {
  const who = props.playerNames?.[s.playerId] ?? `#${s.playerId}`;
  const carrier = s.planes.map(p => short(p).replace(/^MiG-31K\s*\(S\)$/, "MiG-31K核")).join("/");
  return carrier ? `${who}(${carrier})` : who;
}

function suspectTitle(s: EnemyNukeSuspect): string {
  const who = props.playerNames?.[s.playerId] ?? `#${s.playerId}`;
  return `疑似携带核弹：${who}\n机型：${s.planes.join(" / ")}\n近 ${s.totalGames} 场战报出现 ${s.seenGames} 场（核弹 CD 46 分钟，一局仅用一次，不记录冷却）`;
}

function enemyTimeLabel(t: EnemyTimer): string | null {
  const maxReady = Math.max(t.readyAt, t.readyAtMax);
  if (maxReady <= now.value) return null;
  const hasRange = t.readyAtMax - t.readyAtMin >= 15_000;
  if (hasRange) {
    const lo = Math.max(0, Math.ceil((t.readyAtMin - now.value) / 1000));
    const hi = Math.max(0, Math.ceil((t.readyAtMax - now.value) / 1000));
    return `${clock(lo)}~${clock(hi)}`;
  }
  const left = Math.max(0, Math.ceil((t.readyAt - now.value) / 1000));
  return `${t.confidence === "likely" ? "~" : ""}${clock(left)}`;
}

function enemyProgress(t: EnemyTimer): number {
  return Math.min(1, Math.max(0, (now.value - t.startedAt) / Math.max(1, t.readyAt - t.startedAt)));
}

function enemyTimerTitle(t: EnemyTimer): string {
  const lines = [`敌方 ${t.name}${t.confidence === "likely" ? "（推断）" : ""} · ${t.cost} 分`];
  if (t.options.length) lines.push(t.options.join(" + "));
  if (t.readyAtMax - t.readyAtMin >= 15_000) {
    lines.push(`阵亡冷却区间 ${clock(Math.round((t.readyAtMin - t.startedAt) / 1000))}~${clock(Math.round((t.readyAtMax - t.startedAt) / 1000))}（同价位存在多种挂载）`);
  } else {
    lines.push(`阵亡冷却 ${clock(Math.round((t.readyAt - t.startedAt) / 1000))}`);
  }
  lines.push(t.confidence === "confirmed"
    ? (t.visualHit ? "多信号确认（空中标记 + 击杀跳变 + 敌方战报）" : "高置信度锁定（击杀跳变 + 敌方战报）")
    : "推断匹配（存在偏差可能，点 × 可删除误报并降低该造价权重）");
  return lines.join("\n");
}

function threatTitle(t: EnemyThreat): string {
  const lines = [`敌方常见空军 ${t.name} · ${t.cost} 分${t.nuke ? "（核载具）" : ""}`];
  if (t.options.length) lines.push(t.options.join(" + "));
  lines.push(`打空返场 ${clock(t.outOfAmmo)} · 阵亡 ${clock(t.destroyed)}`);
  lines.push(`近战报出现 ${t.seenGames} 场（${t.players} 名敌方玩家）`);
  return lines.join("\n");
}

function ownCardTitle(card: AirCard): string {
  const base = delayTitle(card.name, card, { cost: card.cost, options: card.options });
  const t = waitingTimer(card);
  if (t?.reason === "returned" && !t.calibrated) {
    return `${base}\n未校准上限（≤）：打开一次左侧战机页后由 +1 饼图自动校准真实剩余时间`;
  }
  return t?.calibrated ? `${base}\n✓ 已通过战机页冷却饼图校准真实剩余时间` : base;
}

function short(name: string) {
  if (name.startsWith("AV-8B")) return name.includes("Plus") ? "AV-8B+" : "AV-8B NA";
  return name.replace(/^(F\/A-18[CD]|F-1[56][A-Z]*|F-22|F-35[AB]|F-117|A-10C|B-1B|B-2|B-52H|EA-6B|L-39|C-17|C-27J|C-130J-30|KC-130J)\s.+$/, "$1");
}
</script>

<template>
  <section v-if="hasAnything && (!compact || !minimized)" class="air" :class="{ minimized, compact }" :data-tauri-drag-region="drag">
    <div v-if="!compact" class="air-head" :data-tauri-drag-region="drag">
      <button type="button" class="air-toggle" :title="minimized ? '展开空军计时' : '收起空军计时'" :aria-expanded="!minimized" @click="emit('toggle')">
        <span class="air-caret" :class="{ open: !minimized }">▸</span>空军
      </button>
      <span v-if="!minimized && ownCards.length && !air.namesKnown" class="air-hint" title="首次使用新卡组时打开一次左侧战机页，之后永久缓存">开一次战机页以缓存字形</span>
      <span v-else-if="!minimized && air.enemy.intelReports > 0" class="air-intel num" title="已读取的敌方历史 1.3 战报场数">敌情 {{ air.enemy.intelReports }}场</span>
    </div>

    <div class="reveal body-reveal" :class="{ visible: !minimized }" :inert="minimized"><div class="reveal-content body" :data-tauri-drag-region="drag">
      <div v-if="ownCards.length" class="air-line" :data-tauri-drag-region="drag">
        <span class="line-tag mine">己</span>
        <div class="chips" :data-tauri-drag-region="drag">
          <span
            v-for="card in ownCards" :key="card.key" class="chip own"
            :class="[state(card).nextReason, { ready: state(card).justReady, empty: state(card).available === 0, flying: card.airborne > 0 }]"
            :title="ownCardTitle(card)"
          >
            <span class="chip-name">{{ short(card.name) }}</span>
            <span v-if="ownTimeLabel(card) != null" class="chip-time num">{{ ownTimeLabel(card) }}</span>
            <span v-else-if="state(card).justReady" class="chip-ready">就绪</span>
            <span v-if="waitingTimer(card)?.lostHp" class="chip-note num">伤{{ waitingTimer(card)!.lostHp }}%</span>
            <span v-if="card.airborne" class="chip-flying">空{{ card.airborne > 1 ? card.airborne : "" }}</span>
            <span v-if="card.copies > 1" class="chip-note num">{{ state(card).available }}/{{ card.copies }}</span>
            <span class="chip-bar" :style="{ transform: `scaleX(${state(card).progress})` }" />
          </span>
          <span v-if="compact && !air.namesKnown" class="air-hint-inline" title="首次使用该卡组时打开一次左侧战机页，之后永久缓存">开战机页缓存</span>
        </div>
      </div>

      <div v-if="hasEnemyBlock" class="air-line enemy-line" :data-tauri-drag-region="drag">
        <span class="line-tag enemy" :title="`敌方固定翼多信号追踪 · 已读取 ${air.enemy.intelReports} 场敌方战报`">
          敌<span v-if="air.enemy.spotted > 0" class="spot-dot num" :title="`空域检测到 ${air.enemy.spotted} 个敌机标记`">{{ air.enemy.spotted }}</span>
        </span>
        <div class="chips" :data-tauri-drag-region="drag">
          <span
            v-for="t in enemyTimers" :key="t.key" class="chip enemy-cd"
            :class="[t.confidence, { ready: enemyTimeLabel(t) == null }]"
            :title="enemyTimerTitle(t)"
          >
            <span class="chip-name">{{ short(t.name) }}{{ t.confidence === "likely" ? "?" : "" }}</span>
            <span v-if="enemyTimeLabel(t) != null" class="chip-time num">{{ enemyTimeLabel(t) }}</span>
            <span v-else class="chip-ready enemy-ready">就绪</span>
            <button
              type="button"
              class="chip-dismiss"
              title="误报：删除此条并降低该造价本局权重"
              aria-label="删除误报"
              @click.stop="emit('dismiss', t.key)"
            >×</button>
            <span class="chip-bar enemy-bar" :style="{ transform: `scaleX(${enemyProgress(t)})` }" />
          </span>
          <span
            v-for="s in enemyNukeSuspects" :key="`nuke:${s.playerId}`"
            class="chip enemy-threat nuke"
            :title="suspectTitle(s)"
          >
            <span class="chip-name">☢{{ suspectLabel(s) }}</span>
            <span class="chip-note num">{{ s.seenGames }}/{{ s.totalGames }}</span>
          </span>
          <span
            v-for="th in enemyThreatsIdle" :key="`th:${th.unitId}:${th.cost}`"
            class="chip enemy-threat"
            :title="threatTitle(th)"
          >
            <span class="chip-name">{{ short(th.name) }}</span>
            <span class="chip-note num">{{ th.cost }}</span>
          </span>
          <span v-if="!enemyTimers.length && !enemyNukeSuspects.length && !enemyThreatsIdle.length" class="air-hint-inline num">
            {{ air.enemy.intelReports > 0 ? `已读${air.enemy.intelReports}场` : "待读取战报" }}
          </span>
        </div>
      </div>
    </div></div>
  </section>
</template>

<style scoped>
.air { margin-top: 3px; display: grid; gap: 1px; }
.air.compact { margin-top: 2px; padding-top: 2px; border-top: 1px solid color-mix(in srgb, var(--bax-border) 50%, transparent); gap: 1px; }
.air.minimized { gap: 0; }
.air-head { display: flex; align-items: baseline; gap: 6px; min-height: 15px; }
.air-toggle {
  flex: none; display: inline-flex; align-items: baseline; gap: 2px; padding: 0 3px 0 0; border: 0; background: none;
  color: var(--bax-faint); font: inherit; font-size: 10px; font-weight: 600; cursor: pointer;
}
.air-toggle:hover { color: var(--bax-fg); }
.air-caret { display: inline-block; transition: transform 220ms cubic-bezier(.34, 1.4, .64, 1); }
.air-caret.open { transform: rotate(90deg); }
.air-hint, .air-intel { color: var(--bax-faint); font-size: 10px; font-weight: 400; }
.air-intel { margin-left: auto; }
.air-hint-inline { font-size: 10px; color: var(--bax-faint); align-self: center; }

.body-reveal { display: grid; grid-template-rows: 0fr; opacity: 0; transition: grid-template-rows 220ms cubic-bezier(.16, 1, .3, 1), opacity 160ms ease; }
.body-reveal.visible { grid-template-rows: 1fr; opacity: 1; }
.body-reveal > .body { min-height: 0; overflow: hidden; display: grid; gap: 2px; }

.air-line { display: flex; align-items: center; gap: 3px; min-width: 0; }
.line-tag {
  flex: none; display: inline-flex; align-items: center; justify-content: center; gap: 2px;
  min-width: 16px; height: 15px; padding: 0 3px; border-radius: 2px;
  font-size: 10px; font-weight: 700; line-height: 1;
}
.line-tag.mine { background: color-mix(in srgb, var(--bax-friend) 18%, transparent); color: var(--bax-friend); }
.line-tag.enemy { background: color-mix(in srgb, var(--bax-foe) 18%, transparent); color: var(--bax-foe); }
.spot-dot { font-size: 9px; padding: 0 2px; border-radius: 2px; background: var(--bax-foe); color: #fff; }

.chips { display: flex; flex-wrap: wrap; gap: 2px 3px; min-width: 0; flex: 1; }
.chip {
  position: relative; display: inline-flex; align-items: baseline; gap: 3px; overflow: hidden;
  padding: 1px 4px 2px; border: 1px solid var(--bax-border); border-radius: 3px;
  background: color-mix(in srgb, var(--bax-friend) 8%, transparent); color: var(--bax-fg);
  font-size: 11px; line-height: 1.15; cursor: default; white-space: nowrap;
  transition: background 180ms ease, border-color 180ms ease;
}
.chip.flying { border-color: color-mix(in srgb, var(--bax-friend) 75%, transparent); }
.chip.own .chip-name { font-weight: 600; color: var(--bax-friend); }
.chip-time { font-weight: 700; }
.chip.destroyed .chip-time { color: var(--bax-foe); }
.chip.returned .chip-time { color: var(--bax-warn); }
.chip.empty .chip-name { opacity: .55; }
.chip-note { font-size: 9px; color: var(--bax-faint); }
.chip-flying { font-size: 9px; font-weight: 700; color: var(--bax-friend); }
.chip-ready { font-weight: 700; color: var(--bax-friend); animation: air-ready 900ms ease-in-out infinite; }
.chip-bar {
  position: absolute; inset: auto 0 0; height: 2px; transform-origin: left;
  background: var(--bax-friend); opacity: .8; transition: transform 500ms linear;
}

.chip.enemy-cd {
  background: color-mix(in srgb, var(--bax-foe) 14%, transparent);
  border-color: color-mix(in srgb, var(--bax-foe) 60%, transparent);
  padding-right: 3px;
}
.chip.enemy-cd.likely { border-style: dashed; }
.chip.enemy-cd .chip-name { font-weight: 600; color: var(--bax-foe); }
.chip.enemy-cd .chip-time { color: var(--bax-overlay-value); }
.chip-dismiss {
  flex: none; display: inline-grid; place-items: center;
  width: 13px; height: 13px; margin-left: 1px; padding: 0; border: 0; border-radius: 2px;
  background: transparent; color: var(--bax-muted); font-size: 11px; line-height: 1; cursor: pointer;
}
.chip-dismiss:hover { background: color-mix(in srgb, var(--bax-foe) 35%, transparent); color: #fff; }
.chip-bar.enemy-bar { background: var(--bax-foe); }
.enemy-ready { color: var(--bax-foe); }

.chip.enemy-threat {
  background: color-mix(in srgb, var(--bax-surface-2) 65%, transparent);
  border-color: color-mix(in srgb, var(--bax-foe) 25%, transparent);
  opacity: .84;
}
.chip.enemy-threat .chip-name { font-weight: 500; color: var(--bax-muted); }
.chip.enemy-threat.nuke {
  border-color: #ff2626;
  background: color-mix(in srgb, #ff2626 16%, transparent);
  opacity: 1;
}
.chip.enemy-threat.nuke .chip-name { color: #ff2626; font-weight: 700; }

@keyframes air-ready {
  0%, 100% { opacity: 1; }
  50% { opacity: .35; }
}
@media (prefers-reduced-motion: reduce) {
  .chip-ready { animation: none; }
  .air-caret, .body-reveal { transition: none; }
}
</style>
