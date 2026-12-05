<script setup lang="ts">
import { tr } from "../i18n/vue";
// 比赛记录页里的对局回放：Rust 一侧把本机回放整理成场景（bax-engine replay_scene），这里交给回放查看器播放。
// 查看器和 three.js 较大，由 ReportView 按需加载。观察者跟随战报，回放选项放在画面右上角。
// 界面配色跟随当前皮肤：replay-skin.css 把查看器的 --rv-* 变量接到皮肤上，地图主题由皮肤的 --bax-replay-theme 指定。
import { onBeforeUnmount, onMounted, ref, watch } from "vue";

import { briefingTheme, replayThemes } from "../replay/theme";
import { ReplayViewer, type ViewerPalette } from "../replay/viewer";
import { commands, errorText } from "../shared/engine";
import { appearanceRevision } from "../shared/skin";
import type { ScenePlayer } from "../shared/bindings/ScenePlayer";
import "./replay-skin.css";

const props = defineProps<{ matchId: number; observer: number | null; palette: ViewerPalette }>();
const emit = defineEmits<{ roster: [players: ScenePlayer[]] }>();

const host = ref<HTMLDivElement | null>(null);
const error = ref("");
const selectedSupply = ref<string | null>(null);
let viewer: ReplayViewer | null = null;
let revision = 0;
let themeId = "";

const skinVar = (name: string) => getComputedStyle(document.documentElement).getPropertyValue(name).trim();

/** 当前皮肤指定的回放地图主题；不认识的 id 用简报台。 */
function skinTheme() {
  const id = skinVar("--bax-replay-theme");
  return replayThemes.find(theme => theme.id === id) ?? briefingTheme;
}

/**
 * 回放地图总是深色。战报配色里的队伍色是为页面调的，浅色皮肤的偏暗，画面上换成皮肤给的同色相亮色
 * （--bax-replay-alpha 等，深色皮肤里两者相同，什么也不换）。自定义的玩家色是用户自己选的，不动。
 */
function onMap(palette: ViewerPalette): ViewerPalette {
  const swap = new Map<string, string>();
  for (const key of ["friend", "foe", "alpha", "bravo"]) {
    const page = skinVar(`--bax-${key}`).toLowerCase(), map = skinVar(`--bax-replay-${key}`).toLowerCase();
    if (page && map && page !== map) swap.set(page, map);
  }
  if (!swap.size) return palette;
  const color = (value: string) => swap.get(value.toLowerCase()) ?? value;
  return {
    ...palette,
    teams: { alpha: color(palette.teams.alpha), bravo: color(palette.teams.bravo) },
    stylesFor: players => new Map([...palette.stylesFor(players)].map(([id, style]) => [id, { ...style, color: color(style.color) }])),
  };
}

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
    const theme = skinTheme();
    themeId = theme.id;
    viewer = new ReplayViewer(host.value!, { maps: `${import.meta.env.BASE_URL}replay-maps/`, palette: onMap(props.palette), theme });
    viewer.onChange = () => { selectedSupply.value = viewer?.selectedSupplyText ?? null; };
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
watch(() => props.palette, palette => viewer?.setPalette(onMap(palette)));
watch(() => props.observer, id => { if (id !== null) viewer?.setObserver(id); });
// 换皮肤或个人调整后：地图主题与画面上的队伍色可能变了，画布上的读数（击毁报幕、轨迹图图例）要按新配色重画。
// 战报配色本身也依赖外观，上面的 palette 监听通常会先触发；这里再设一次，setPalette 对相同的颜色不做事
watch(appearanceRevision, () => {
  if (!viewer) return;
  viewer.setPalette(onMap(props.palette));
  const theme = skinTheme();
  if (theme.id === themeId) viewer.refreshStyle();
  else {
    themeId = theme.id;
    viewer.setTheme(theme);
  }
});
</script>

<template>
  <div class="match-replay">
    <div ref="host" class="viewer bax-replay" />
    <p v-if="selectedSupply" class="hint">{{ selectedSupply }}</p>
    <p v-if="error" class="error" role="alert">{{ error }}</p>
    <p class="hint">{{ tr("回放打开时默认总览本局目标区，点击「回到总览」可恢复初始视角。左键拖动旋转，中键或右键拖动平移。默认点选单位或在单位上向上滚轮即可聚焦跟随，向下滚轮或平移可退出。右上角菜单可打开轨迹图，点击底部「返回回放」即可退出。F1 隐藏或显示回放界面。点一下画面后，空格播放暂停，← → 前后五秒。") }}</p>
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
.match-replay p { margin: 6px 0 0; }
.match-replay:has(.rv-ui-hidden) .hint { visibility: hidden; }
</style>
