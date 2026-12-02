<script setup lang="ts">
import { overlayTooltipKey } from "../shared/overlay-tooltip";
import ReplayRoster from "./ReplayRoster.vue";
import PendingNames from "../shared/PendingNames.vue";
import { rosterGroups, type RosterRow } from "../shared/roster";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { computed, nextTick, onMounted, onUnmounted, provide, ref, watch } from "vue";

import { commands, errorText, useAppStatus, useSnapshot } from "../shared/engine";
import { fetchText, mmss, percent, phaseNames, rating } from "../shared/format";
import { saveSetting, useSetting } from "../shared/settings";
import { useSkin } from "../shared/skin";
import { useNow } from "../shared/useNow";
import { useCurrentReport } from "../shared/useCurrentReport";
import { logStatus, matchSpecs, rosterSummary, waitingSummary, showOverlaySpecs } from "../shared/match-presentation";
import AnimatedNumber from "../shared/AnimatedNumber.vue";
import SpecIcon from "../shared/SpecIcon.vue";
import PlayerBadges from "../shared/PlayerBadges.vue";
import UnitPreferenceBadge from "../shared/UnitPreferenceBadge.vue";
import { usePlayerValues } from "../shared/usePlayerValues";
import MaggotRating from "../shared/MaggotRating.vue";
import { shown } from "../shared/player-display";
import { useMaggotRatings } from "../shared/useMaggotRatings";
import { OverlayAutomation } from "../shared/overlay-automation";

const snapshot = useSnapshot();
const status = useAppStatus();
useSkin(snapshot);
const appearance = useSetting(snapshot, "ui.overlay");
const now = useNow(250);

const replay = computed(() => snapshot.value?.replay ?? null);
const current = computed(() => replay.value ? null : snapshot.value?.current ?? null);
const locked = computed(() => status.value?.overlayLocked ?? false);
const failure = ref<string | null>(null);
const expanded = ref(appearance.value.expanded);
const automaticMotion = ref(false);
function setExpanded(value: boolean, automatic = false) {
  if (expanded.value === value) return;
  automaticMotion.value = automatic;
  expanded.value = value;
}
const automation = new OverlayAutomation();
const { report: result, failure: reportFailure } = useCurrentReport(snapshot, () =>
  replay.value?.matchId ?? (current.value?.phase === "ended" ? current.value.matchId : null));
const displayMap = computed(() => replay.value
  ? replay.value.map ?? (result.value?.matchId === replay.value.matchId ? result.value.map : null)
  : current.value?.map);
const specsVisible = computed(() => showOverlaySpecs(current.value, result.value));
const specsFor = (p: RosterRow) => matchSpecs(p, current.value, result.value);
const ratingResults = computed(() => new Map(result.value?.analysis?.players.map(p => [p.id, p]) ?? []));
const selfResult = computed(() => ratingResults.value.get(result.value?.selfId ?? snapshot.value?.selfId ?? -1));
const selfDelta = computed(() => {
  const p = selfResult.value;
  return p?.newRating != null && p.oldRating != null ? p.newRating - p.oldRating : null;
});
function deltaFor(id: number | null) {
  const p = id == null ? null : ratingResults.value.get(id);
  return p?.newRating != null && p.oldRating != null ? p.newRating - p.oldRating : null;
}
watch(() => appearance.value.expanded, value => setExpanded(value));
let replayId: number | null = null;
let beforeReplay = false;
watch([current, replay, appearance, now], () => {
  if (replay.value) {
    if (replayId == null) beforeReplay = expanded.value;
    if (replayId !== replay.value.matchId && appearance.value.autoExpand) setExpanded(true, true);
    replayId = replay.value.matchId;
    return;
  }
  if (replayId != null) {
    replayId = null;
    setExpanded(appearance.value.autoExpand ? beforeReplay : appearance.value.expanded);
  }
  const next = automation.update(current.value, appearance.value, now.value);
  if (next != null) setExpanded(next, true);
}, { immediate: true });

// ---------------------------------------------------------------- 计时

const elapsed = computed(() => {
  const clock = current.value?.clock;
  return clock ? now.value - clock.startAt : null;
});

const timer = computed(() => {
  const m = current.value;
  if (!m) return "";
  if (m.phase === "ended") return "已结束";
  if (elapsed.value == null) return m.rejoined ? "未校准" : "";
  return elapsed.value < 0 ? `准备 ${mmss(-elapsed.value)}` : mmss(elapsed.value);
});

/** 下一条还没到点的提醒。 */
const nextReminder = computed(() => {
  if (replay.value) return null;
  const list = snapshot.value?.reminders ?? [];
  const pending = list
    .filter((r) => r.enabled && r.outcome == null && r.fireAt != null && r.fireAt > now.value)
    .sort((a, b) => (a.fireAt ?? 0) - (b.fireAt ?? 0));
  const first = pending[0];
  return first && first.fireAt != null ? { label: first.label, inMs: first.fireAt - now.value } : null;
});

/** 15 秒内刚触发的提醒。 */
const activeAlert = computed(() => {
  const alert = snapshot.value?.alert;
  if (!alert || alert.matchId !== current.value?.matchId) return null;
  return now.value - alert.at < 15_000 ? alert : null;
});

// ---------------------------------------------------------------- 队伍

function beforeRating(p: RosterRow): number | null {
  return (p.id != null ? ratingResults.value.get(p.id)?.oldRating : null) ?? p.profile?.rating ?? null;
}
const teams = computed(() => rosterGroups(current.value)
  .map(g => {
    const values = g.players.flatMap(p => beforeRating(p) != null ? [beforeRating(p)!] : []);
    return { ...g, rated: values.length, averageValue: values.length ? values.reduce((a, b) => a + b, 0) / values.length : null };
  }));

const preferences = usePlayerValues(() => shown(snapshot.value, "overlay", "unitPreference")
  ? teams.value.flatMap(group => group.players.map(p => p.id)) : [], commands.unitPreferences);
const maggotRatings = useMaggotRatings(() => !shown(snapshot.value, "overlay", "rating") ? [] :
  teams.value.flatMap(group => group.players.map(p => p.id)),
);

/**
 * 收起时的双色计量条：按 ELO 的期望得分公式，由两队均分差算出左边一队的胜率，
 * E = 1 / (1 + 10^((右 − 左) / 400))。均分只算有 ELO 的玩家。
 */
const meter = computed(() => {
  if (!current.value?.rosterKnown) return null;
  const [left, right] = teams.value.filter(g => g.key !== "spectators");
  if (!left || !right) return null;
  const a = left.averageValue;
  const b = right.averageValue;
  if (a == null || b == null) return { left, right, share: 0.5, known: false, title: "" };
  const share = 1 / (1 + 10 ** ((b - a) / 400));
  const diff = Math.round(a - b);
  const title = [
    `${left.title}胜率 ${percent(share)}，${right.title}胜率 ${percent(1 - share)}（按 ELO 均分差估算）`,
    `均分差 ${diff > 0 ? "+" : ""}${diff}`,
    `有 ELO 的玩家：${left.title} ${left.rated}/${left.count}，${right.title} ${right.rated}/${right.count}`,
  ].join("\n");
  return { left, right, share, known: true, title };
});

const emptyText = computed(() => {
  const log = snapshot.value?.log;
  const state = logStatus(log);
  if (state.needsDirectory) return `${state.text} 可在主窗口选择目录。`;
  return log?.ready ? "等待进入对局" : state.text;
});

function playerTitle(p: RosterRow): string {
  const parts: string[] = [];
  if (p.note) parts.push(`备注：${p.note}`);
  if (p.logName && p.logName !== p.name) parts.push(`日志名 ${p.logName}`);
  const e = p.encounters;
  if (e.total > 0) parts.push(`以前同场 ${e.total} 次（队友 ${e.asTeammate}，对手 ${e.asOpponent}）`);
  if (p.profile && !p.profileCurrent) parts.push("资料不是这场比赛取得的");
  const state = fetchText(p.fetch);
  if (state) parts.push(state);
  const result = p.id != null ? ratingResults.value.get(p.id) : null;
  if (result?.oldRating != null && result.newRating != null) parts.push(`赛前 ELO ${rating(result.oldRating)} → 赛后 ${rating(result.newRating)}`);
  return parts.join("\n");
}

// ---------------------------------------------------------------- 操作

async function run(action: () => Promise<void>) {
  failure.value = null;
  try {
    await action();
  } catch (error) {
    failure.value = errorText(error);
  }
}

const toggleExpanded = () => {
  setExpanded(!expanded.value);
  return run(() => saveSetting(appearance.value, "ui.overlay", { expanded: expanded.value }));
};

// ---------------------------------------------------------------- 锁定后锁按钮仍可点

// 锁定时窗口整体鼠标穿透。外壳轮询鼠标位置，鼠标落在这里报告的锁按钮上时暂时不穿透，
// 并用事件告诉页面显示悬停样式：恢复穿透后页面收不到鼠标离开，`:hover` 会卡住。
const lockButton = ref<HTMLElement | null>(null);
const lockHot = ref(false);
let lastHotspot = "";

function reportHotspot() {
  const rect = lockButton.value?.getBoundingClientRect();
  const scale = window.devicePixelRatio || 1;
  const hotspot = rect
    ? { x: rect.left * scale, y: rect.top * scale, width: rect.width * scale, height: rect.height * scale }
    : null;
  const key = JSON.stringify(hotspot);
  if (key === lastHotspot) return;
  lastHotspot = key;
  commands.setOverlayHotspot(hotspot).catch(() => {
    lastHotspot = "";
  });
}

watch(locked, async () => {
  lockHot.value = false;
  await nextTick();
  reportHotspot();
});

// ---------------------------------------------------------------- 窗口大小跟随内容

const panel = ref<HTMLElement | null>(null);
let observer: ResizeObserver | null = null;
let lastSize = "";
const tipTop = ref(0);
let tipBottom = 0;
let tipOpen = false;
let baseScreenTop = 0;
let tipWorkHeight = screen.availHeight;
let fitting = false;

provide(overlayTooltipKey, {
  bounds() {
    const rect = panel.value!.getBoundingClientRect();
    const monitorTop = (screen as Screen & { availTop?: number }).availTop ?? 0;
    if (!tipOpen) {
      baseScreenTop = window.screenY + rect.top - monitorTop;
      tipWorkHeight = screen.availHeight;
    }
    return { width: rect.width, height: tipWorkHeight, panelTop: rect.top, originTop: rect.top - tipTop.value, panelLeft: rect.left,
      panelHeight: rect.height, screenTop: baseScreenTop };
  },
  fit(top, bottom) {
    tipOpen = true;
    tipTop.value = top;
    tipBottom = bottom;
    void fitWindow();
  },
  release() {
    tipOpen = false;
    tipTop.value = 0;
    tipBottom = 0;
    void fitWindow();
  },
});
let layoutFrame = 0;

const workArea = ref({ width: screen.availWidth, height: screen.availHeight });
function onWindowResize() {
  if (workArea.value.width !== screen.availWidth || workArea.value.height !== screen.availHeight) {
    workArea.value = { width: screen.availWidth, height: screen.availHeight };
  }
  reportHotspot();
}

async function fitWindow() {
  const el = panel.value;
  if (!el || !snapshot.value) return;
  const rect = el.getBoundingClientRect();
  const width = Math.ceil(rect.width);
  const height = Math.ceil(rect.height + tipTop.value + tipBottom);
  const inset = tipOpen ? tipTop.value : null;
  const key = `${width}x${height}/${inset}`;
  if (fitting) return;
  if (key === lastSize || width === 0 || height === 0) return;
  lastSize = key;
  // 由外壳改大小：开启吸附边缘时要和位置一起算（贴着下边展开时保持贴边）
  fitting = true;
  try {
    await commands.fitOverlay(width, height, inset);
  } catch {
    lastSize = "";
  } finally {
    fitting = false;
    if (lastSize) void fitWindow();
  }
}

function relayout() {
  fitWindow();
  reportHotspot();
}

let unlistenHover: (() => void) | null = null;

onMounted(async () => {
  observer = new ResizeObserver(() => { cancelAnimationFrame(layoutFrame); layoutFrame = requestAnimationFrame(relayout); });
  if (panel.value) observer.observe(panel.value);
  // 换到缩放比例不同的显示器时 devicePixelRatio 会变
  window.addEventListener("resize", onWindowResize);
  unlistenHover = await getCurrentWebviewWindow().listen<boolean>("bax://overlay-lock-hover", (event) => {
    lockHot.value = event.payload;
  });
});
onUnmounted(() => {
  observer?.disconnect();
  cancelAnimationFrame(layoutFrame);
  window.removeEventListener("resize", onWindowResize);
  unlistenHover?.();
});
watch(appearance, () => requestAnimationFrame(relayout));
</script>

<template>
  <div
    ref="panel"
    class="panel"
    :class="{ unlocked: !locked, alerting: activeAlert, 'automatic-motion': automaticMotion, 'no-motion': !appearance.animations }"
    :style="{
      '--bax-opacity': appearance.opacity,
      '--bax-fade-position': `${appearance.fadePosition * 100}%`,
      '--bax-edge-opacity': appearance.opacity * appearance.fadeEndOpacity,
      zoom: appearance.scale,
      top: tipTop / appearance.scale + 'px',
      width: Math.min(appearance.width, workArea.width / appearance.scale) + 'px',
      maxHeight: workArea.height / appearance.scale + 'px',
    }"
  >
    <header :data-tauri-drag-region="locked ? undefined : ''">
      <span class="phase" :class="current?.phase" :data-tauri-drag-region="locked ? undefined : ''">
        {{ replay ? "回放" : current ? phaseNames[current.phase] : "BAX" }}
      </span>
      <span class="map" :title="displayMap ?? undefined" :data-tauri-drag-region="locked ? undefined : ''">{{ displayMap }}</span>
      <span class="timer num" :class="{ countdown: (elapsed ?? 0) < 0, 'replay-id': !!replay }">{{ replay ? `#${replay.matchId}` : timer }}</span>
      <span class="tools">
        <template v-if="!locked">
          <button :title="expanded ? '收起' : '展开'" :aria-expanded="expanded" @click="toggleExpanded">
            <svg viewBox="0 0 16 16" aria-hidden="true">
              <path class="expand-chevron" :class="{ expanded }" d="M3.5 6L8 10.5L12.5 6" />
            </svg>
          </button>
          <button title="打开主窗口" @click="run(commands.openMainWindow)">
            <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3 4.5h10M3 8h10M3 11.5h10" /></svg>
          </button>
        </template>
        <button
          ref="lockButton"
          :class="{ hot: lockHot }"
          :title="locked ? '解锁：可以拖动、点击' : '锁定：鼠标穿透到游戏'"
          @click="run(() => commands.setOverlayLocked(!locked))"
        >
          <svg viewBox="0 0 16 16" aria-hidden="true">
            <rect x="3.5" y="7.25" width="9" height="6.25" rx="1.5" />
            <path :d="locked ? 'M5.5 7.25V5.5a2.5 2.5 0 0 1 5 0v1.75' : 'M5.5 7.25V5.5a2.5 2.5 0 0 1 4.85-.85'" />
          </svg>
        </button>
        <button v-if="!locked" title="隐藏" @click="run(() => commands.setOverlayVisible(false))">
          <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M4.5 4.5l7 7M11.5 4.5l-7 7" /></svg>
        </button>
      </span>
    </header>
    <div v-if="current" class="match-context" role="status">{{ rosterSummary(current, result) || waitingSummary(current) }}</div>

    <div v-if="activeAlert" class="alert">⏰ {{ activeAlert.label }}</div>
    <div v-else-if="nextReminder && current?.phase !== 'ended'" class="next">
      {{ nextReminder.label }} · 还有 <span class="num">{{ mmss(nextReminder.inMs) }}</span>
    </div>

    <ReplayRoster v-if="replay" :replay="replay" :report="result" :self-id="snapshot?.selfId ?? null" :expanded="expanded"
      @player="id => run(() => commands.openBatracePlayer(id))" />
    <template v-else-if="current">
      <div v-if="meter" class="reveal meter-reveal" :class="{ visible: !expanded }" :aria-hidden="expanded" :inert="expanded"><div class="reveal-content">
      <section class="meter" :title="meter.title">
        <div class="meter-head">
          <span class="side" :class="meter.left.tone">
            <span class="side-title">{{ meter.left.title }}</span>
            <AnimatedNumber class="side-avg" :value="meter.left.averageValue" :enabled="appearance.animations" />
          </span>
          <span v-if="meter.known" class="odds num">
            <span :class="meter.left.tone">{{ percent(meter.share) }}</span>
            <span class="odds-label">胜率</span>
            <span :class="meter.right.tone">{{ percent(1 - meter.share) }}</span>
          </span>
          <span v-else class="odds odds-label">等待资料</span>
          <span class="side" :class="meter.right.tone">
            <AnimatedNumber class="side-avg" :value="meter.right.averageValue" :enabled="appearance.animations" />
            <span class="side-title">{{ meter.right.title }}</span>
          </span>
        </div>
        <div class="bar" :class="{ unknown: !meter.known }">
          <span class="fill" :class="meter.left.tone" :style="{ width: `${meter.share * 100}%` }" />
          <span class="fill" :class="meter.right.tone" />
        </div>
      </section>
      </div></div>
      <div class="reveal roster-reveal" :class="{ visible: expanded }" :aria-hidden="!expanded" :inert="!expanded"><div class="reveal-content">
      <PendingNames :match="current" />
      <div v-if="current.phase === 'ended'" class="result-summary" role="status">
        <template v-if="selfDelta != null"><span>本场 ELO</span><AnimatedNumber :key="current.matchId" class="result-delta" :class="{ gain: selfDelta > 0, loss: selfDelta < 0 }" :value="selfDelta" signed :enabled="appearance.animations" /><span class="result-total">{{ rating(selfResult?.oldRating) }} → {{ rating(selfResult?.newRating) }}</span></template>
        <span v-else class="next">{{ result ? '本场没有 ELO 变化数据' : '比赛已结束 · 等待加分数据' }}</span>
      </div>
      <section
        v-for="block in teams"
        :key="block.key"
        class="team"
        :class="block.tone"
      >
        <div class="team-head">
          <span class="team-title">{{ block.title }}</span>
          <span v-if="current.rosterKnown && block.key !== 'spectators'" class="team-avg num">{{ current.phase === 'ended' ? '赛前均分' : '均分' }} <AnimatedNumber :value="block.averageValue" :enabled="appearance.animations" /></span>
          <span class="team-count num">{{ block.count }} 人</span>
        </div>
        <ul>
          <li
            v-for="p in block.players"
            :key="p.key"
            :class="{ self: p.isSelf, stale: p.profile && !p.profileCurrent }"
            :title="playerTitle(p)"
          >
            <span class="leading-preference"><UnitPreferenceBadge :preference="preferences[p.id]" /></span>
            <span class="elo num">{{ rating(beforeRating(p)) }}</span>
            <AnimatedNumber v-if="deltaFor(p.id) != null" class="rating-delta" :class="{ gain: deltaFor(p.id)! > 0, loss: deltaFor(p.id)! < 0 }" :value="deltaFor(p.id)" signed :enabled="appearance.animations" />
            <span v-else class="lv num">{{ p.displayLevel != null ? `Lv${p.displayLevel}` : "" }}</span>
            <span class="wr num">{{ percent(p.profile?.ranked?.winRate) }}</span>
            <span class="met num">{{ p.encounters.total > 0 ? `遇${p.encounters.total}` : "" }}</span>
            <span class="name">
              <span class="name-line">
                <a class="nickname" :href="`https://dash.batrace.top/player/${p.id}`" target="_blank" rel="noopener noreferrer" :title="`${p.name} · 在浏览器中打开 BATrace 玩家页面`" @click.prevent="run(() => commands.openBatracePlayer(p.id))">{{ p.name }}</a>
                <PlayerBadges page="overlay" :row="p" />
                <MaggotRating numeric v-if="shown(snapshot, 'overlay', 'rating')" :rating="maggotRatings[p.id]" />
              </span>
              <span v-if="p.note" class="note" :title="p.note">{{ p.note }}</span>
              <span class="spec-reveal" :class="{ visible: specsVisible && specsFor(p).length }" :aria-hidden="!specsVisible || !specsFor(p).length">
                <span class="spec-hint" :title="specsFor(p).map(s => s.name).join(' + ')"><span>本局专精</span><SpecIcon v-for="spec in specsFor(p).slice(0, 2)" :key="spec.ids[0]" :id="spec.ids[0]!" :label="spec.name" /></span>
              </span>
            </span>
            <span
              v-if="p.fetch.state !== 'idle'"
              class="fetch"
              :class="p.fetch.state"
              :title="fetchText(p.fetch)"
            >
              {{ p.fetch.state === "failed" ? "!" : "…" }}
            </span>
          </li>
        </ul>
      </section>
      </div></div>

    </template>
    <div v-else class="empty">{{ emptyText }}</div>

    <div v-if="failure || reportFailure" class="failure">{{ failure || reportFailure }}</div>
  </div>
</template>

<style scoped>
.match-context { margin-top: 4px; color: var(--bax-muted); font-size: 11px; }
.spec-reveal { display: grid; grid-template-rows: 0fr; opacity: 0; transition: grid-template-rows 220ms cubic-bezier(.16, 1, .3, 1), opacity 160ms ease-out; }
.spec-reveal.visible { grid-template-rows: 1fr; opacity: 1; }
.spec-hint { display: flex; align-items: center; min-height: 0; overflow: hidden; gap: 4px; color: var(--bax-muted); font-size: 10px; }
.spec-hint .spec-icon { width: 22px; height: 22px; }
.panel {
  --reveal-duration: 240ms;
  --reveal-easing: cubic-bezier(.16, 1, .3, 1);
  box-sizing: border-box;
  overflow-y: auto;
  padding: 8px 10px 10px;
  border-radius: var(--bax-radius);
  /* 左缘的不透明度按设置淡出；皮肤可以用 --bax-overlay-fade-depth 只取一部分淡出深度（默认 1，完全按设置） */
  background: linear-gradient(to right, rgb(var(--bax-bg-rgb) / calc(var(--bax-opacity) - (var(--bax-opacity) - var(--bax-edge-opacity)) * var(--bax-overlay-fade-depth))) 0%, rgb(var(--bax-bg-rgb) / var(--bax-opacity)) var(--bax-fade-position));
  /* 渐变铺满边框所在的一圈；默认从内边距开始，透明边框下会平铺出另一端的颜色 */
  background-origin: border-box;
  border: var(--bax-overlay-border);
  font-size: 13px;
  line-height: 1.35;
  position: relative;
}
/* 解锁可拖动时，皮肤可以在面板上沿画一条标记（--bax-overlay-service-mark），绝对定位，不占位置 */
.panel.unlocked::before {
  content: "";
  position: absolute;
  inset: 0 0 auto;
  height: 4px;
  background: var(--bax-overlay-service-mark);
  pointer-events: none;
}
.panel.automatic-motion { --reveal-duration: 720ms; }
.reveal { display: grid; grid-template-rows: 0fr; opacity: 0; transition: grid-template-rows var(--reveal-duration) var(--reveal-easing), opacity var(--reveal-duration) var(--reveal-easing); }
.reveal.visible { grid-template-rows: 1fr; opacity: 1; }
.reveal-content { min-height: 0; overflow: hidden; }
.expand-chevron { transform-origin: center; transition: transform var(--reveal-duration) var(--reveal-easing); }
.expand-chevron.expanded { transform: rotate(180deg); }
.result-summary { display: flex; align-items: baseline; gap: 10px; padding-top: 8px; }
.result-delta { font-size: 23px; font-weight: 600; animation: result-arrive 450ms cubic-bezier(.16, 1, .3, 1); }
.result-total { font-size: 11px; color: var(--bax-muted); }
.gain { color: var(--bax-good); }
.loss { color: var(--bax-bad); }
.rating-delta { text-align: right; font-size: 11px; font-weight: 600; }
@keyframes result-arrive { from { transform: translateY(5px); opacity: .4; } to { transform: translateY(0); opacity: 1; } }
.no-motion *, .no-motion { animation: none !important; transition: none !important; }
@media (prefers-reduced-motion: reduce) { .panel, .panel * { animation: none !important; transition-duration: 0s !important; } }

.panel.unlocked {
  border: var(--bax-overlay-unlocked-border);
}

.panel.alerting {
  animation: flash 1s ease-in-out 5;
}

@keyframes flash {
  50% {
    box-shadow: inset 0 0 0 2px var(--bax-warn);
  }
}

header {
  /* 标题行可以有自己的底色与一套文字颜色（皮肤把它做成深色读数条）；默认透明，颜色同全局。
     --bax-overlay-head-bleed 为 1 时铺满到面板边缘，为 0 时保持原来的位置 */
  --bax-fg: var(--bax-overlay-head-fg);
  --bax-muted: var(--bax-overlay-head-muted);
  --bax-surface-2: var(--bax-overlay-head-surface);
  --bax-good: var(--bax-overlay-head-good);
  --bax-warn: var(--bax-overlay-head-warn);
  --bax-overlay-value: var(--bax-overlay-head-value);
  display: flex;
  align-items: center;
  gap: 8px;
  min-height: 24px;
  margin: calc(-8px * var(--bax-overlay-head-bleed)) calc(-10px * var(--bax-overlay-head-bleed)) 0;
  padding: calc(6px * var(--bax-overlay-head-bleed)) calc(10px * var(--bax-overlay-head-bleed));
  background: var(--bax-overlay-head-bg);
}

.phase {
  font-size: 11px;
  padding: 1px 6px;
  border-radius: var(--bax-radius-xs);
  background: var(--bax-surface-2);
  color: var(--bax-muted);
  white-space: nowrap;
}

.phase.inBattle {
  color: var(--bax-good);
}

.phase.deployment {
  color: var(--bax-warn);
}

.map {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: var(--bax-muted);
}

.timer {
  font-size: 18px;
  font-weight: 600;
  font-stretch: var(--bax-display-stretch);
  color: var(--bax-overlay-value);
}

.timer.replay-id { font-size:12px; }
.timer.countdown {
  color: var(--bax-warn);
  font-size: 15px;
}

.tools {
  display: flex;
  gap: 2px;
}

.tools button {
  display: grid;
  place-items: center;
  width: 24px;
  height: 24px;
  padding: 0;
  border: none;
  border-radius: var(--bax-radius-xs);
  background: transparent;
  color: var(--bax-muted);
  cursor: pointer;
}

.tools svg {
  width: 16px;
  height: 16px;
  fill: none;
  stroke: currentColor;
  stroke-width: 1.6;
  stroke-linecap: round;
  stroke-linejoin: round;
}

/* 锁定时页面收不到鼠标离开，悬停样式由外壳的事件驱动（.hot），不用 :hover */
.panel.unlocked .tools button:hover,
.tools button.hot {
  background: var(--bax-surface-2);
  color: var(--bax-fg);
}

/* ---------------------------------------------------------------- 颜色 */

.mine {
  --tone: var(--bax-friend);
}

.enemy {
  --tone: var(--bax-foe);
}

.alpha {
  --tone: var(--bax-alpha);
}

.bravo {
  --tone: var(--bax-bravo);
}

/* ---------------------------------------------------------------- 收起时的计量条 */

.meter {
  margin-top: 8px;
}

.meter-head {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 8px;
}

.side {
  display: flex;
  align-items: baseline;
  gap: 6px;
}

.side-title {
  font-weight: 600;
  color: var(--tone);
}

.side-avg {
  font-size: 15px;
  font-weight: 600;
  color: var(--bax-overlay-value);
}

.odds {
  display: flex;
  align-items: baseline;
  gap: 6px;
  font-weight: 600;
}

.odds .mine,
.odds .enemy,
.odds .alpha,
.odds .bravo {
  color: var(--tone);
}

.odds-label {
  font-size: 11px;
  font-weight: 400;
  color: var(--bax-faint);
}

.bar {
  display: flex;
  gap: 2px;
  height: 6px;
  margin-top: 4px;
}

.bar .fill {
  border-radius: min(3px, var(--bax-radius-xs));
  background: var(--tone);
  transition: width 420ms var(--reveal-easing);
}

.bar .fill:last-child {
  flex: 1;
}

.bar.unknown .fill {
  background: var(--bax-surface-2);
}

.alert {
  margin-top: 6px;
  padding: 4px 8px;
  border-radius: var(--bax-radius-xs);
  background: color-mix(in srgb, var(--bax-warn) 18%, transparent);
  color: var(--bax-warn);
  font-weight: 600;
}

.next {
  margin-top: 4px;
  font-size: 11px;
  color: var(--bax-faint);
}

.team {
  margin-top: 8px;
}

.team-head {
  display: flex;
  align-items: baseline;
  gap: 8px;
  padding-bottom: 2px;
  border-bottom: 1px solid var(--bax-border);
}

.team-title {
  font-weight: 600;
  color: var(--tone, var(--bax-fg));
}

.team-avg {
  margin-left: auto;
  color: var(--bax-fg);
}

.team-count {
  color: var(--bax-faint);
  font-size: 11px;
}

ul {
  list-style: none;
  margin: 2px 0 0;
  padding: 0;
}

li {
  display: grid;
  grid-template-columns: 40px 38px 34px 32px minmax(0, 1fr) 12px;
  align-items: center;
  gap: 4px;
  padding: 1px 2px;
  border-radius: var(--bax-radius-xs);
}

.leading-preference { display:none; }
.roster-reveal:has(.leading-preference > span) .team li { grid-template-columns: 17px 40px 38px 34px 32px minmax(0, 1fr) 12px; }
.roster-reveal:has(.leading-preference > span) .leading-preference { display:grid; place-items:center; }

li.self {
  background: var(--bax-self-bg);
  box-shadow: inset 2px 0 0 var(--bax-self-edge);
}
.panel.unlocked li:hover, .panel.unlocked li:focus-within { background: var(--bax-row-hover); }

.elo {
  font-weight: 600;
  text-align: right;
}

.elo, .side-avg, .team-avg .num, .rating-delta, .result-delta, .result-total {
  text-shadow: var(--bax-overlay-halo);
}

li.stale .elo {
  color: var(--bax-muted);
}

.lv,
.wr {
  color: var(--bax-muted);
  font-size: 11px;
  text-align: right;
}

.met {
  font-size: 11px;
  color: var(--bax-accent-text);
}

.name {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.name-line { display: flex; align-items: center; gap: 2px; }
.nickname, .note { min-width: 0; overflow: hidden; text-overflow: ellipsis; }
.nickname { flex: 0 1 auto; }
.note {
  display: block;
  color: var(--bax-warn);
  font-size: 11px;
}

.name a { color: inherit; text-decoration: underline; text-decoration-color: var(--bax-faint); text-underline-offset: 3px; }
.name a:hover { color: var(--bax-accent-text); text-decoration-color: currentColor; }
.name a:focus-visible { outline: 2px solid var(--bax-accent); outline-offset: 2px; border-radius: min(2px, var(--bax-radius-xs)); }

.fetch {
  color: var(--bax-faint);
  font-size: 11px;
}

.fetch.failed {
  color: var(--bax-bad);
  font-weight: 700;
}

.empty {
  margin-top: 6px;
  color: var(--bax-muted);
}

.failure {
  margin-top: 6px;
  font-size: 11px;
  color: var(--bax-bad);
}
</style>
