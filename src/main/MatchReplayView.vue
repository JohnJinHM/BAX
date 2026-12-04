<script setup lang="ts">
// 比赛记录页里的对局回放：Rust 一侧把本机回放整理成场景（bax-engine replay_scene），这里交给回放查看器播放。
// 查看器和 three.js 较大，由 ReportView 按需加载。观察者跟随战报，回放选项放在画面右上角。
import { onBeforeUnmount, onMounted, ref, watch } from "vue";

import { ReplayViewer, type ViewerPalette } from "../replay/viewer";
import { commands, errorText } from "../shared/engine";
import type { ScenePlayer } from "../shared/bindings/ScenePlayer";

const props = defineProps<{ matchId: number; observer: number | null; palette: ViewerPalette }>();
const emit = defineEmits<{ roster: [players: ScenePlayer[]] }>();

const host = ref<HTMLDivElement | null>(null);
const error = ref("");
let viewer: ReplayViewer | null = null;
let revision = 0;

async function load() {
  if (!viewer) return;
  const request = ++revision;
  error.value = "";
  viewer.clear("正在整理回放…");
  try {
    const scene = await commands.replayScene(props.matchId);
    if (request !== revision || !viewer) return;
    if (!scene) {
      viewer.clear("本机未找到本场回放。");
      return;
    }
    emit("roster", scene.players);
    await viewer.load(scene, props.observer);
  } catch (e) {
    if (request !== revision || !viewer) return;
    error.value = errorText(e);
    viewer.clear("回放无法播放。");
  }
}

onMounted(() => {
  try {
    viewer = new ReplayViewer(host.value!, { maps: `${import.meta.env.BASE_URL}replay-maps/`, palette: props.palette });
    void load();
  } catch (e) {
    host.value?.replaceChildren();
    error.value = errorText(e);
  }
});
onBeforeUnmount(() => {
  revision++;
  viewer?.dispose();
  viewer = null;
});
watch(() => props.matchId, () => void load());
watch(() => props.palette, palette => viewer?.setPalette(palette));
watch(() => props.observer, id => { if (id !== null) viewer?.setObserver(id); });
</script>

<template>
  <div class="match-replay">
    <div ref="host" class="viewer" />
    <p v-if="error" class="error" role="alert">{{ error }}</p>
    <p class="hint">左键拖动旋转，中键或右键拖动平移。默认点选单位或在单位上向上滚轮即可聚焦跟随，向下滚轮或平移可退出。右上角菜单可打开轨迹图或返回回放。F1 隐藏或显示回放界面。点一下画面后，空格播放暂停，← → 前后五秒。</p>
  </div>
</template>

<style scoped>
.match-replay { margin-top: 10px; }
.viewer {
  height: clamp(380px, 60vh, 660px);
  border-radius: var(--bax-radius-sm);
  overflow: hidden;
  border: 1px solid var(--bax-border);
}
.viewer :deep(.rv-transport) {
  --rv-bg: var(--bax-surface);
  --rv-surface: var(--bax-surface);
  --rv-surface-2: var(--bax-surface-2);
  --rv-fg: var(--bax-fg);
  --rv-muted: var(--bax-muted);
  --rv-soft: var(--bax-soft);
  --rv-border: var(--bax-border);
  --rv-accent: var(--bax-accent);
  --rv-heat-color: var(--bax-accent);
  --rv-seek-fill: var(--bax-accent);
  --rv-seek-track: var(--bax-faint);
  color: var(--rv-fg);
}
.match-replay p { margin: 6px 0 0; }
.match-replay:has(.rv-ui-hidden) .hint { visibility: hidden; }
</style>
