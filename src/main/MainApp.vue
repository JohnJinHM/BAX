<script setup lang="ts">
import { computed, nextTick, ref } from "vue";

import { useAppStatus, useSnapshot } from "../shared/engine";
import { errorNames } from "../shared/format";
import { logStatus } from "../shared/match-presentation";
import { useSkin } from "../shared/skin";
import HistoryPanel from "./HistoryPanel.vue";
import MatchPanel from "./MatchPanel.vue";
import { currentTab as tab } from "./navigation";
import PlayersPanel from "./PlayersPanel.vue";
import RemindersPanel from "./RemindersPanel.vue";
import SettingsPanel from "./SettingsPanel.vue";

const snapshot = useSnapshot();
const appStatus = useAppStatus();
useSkin(snapshot);
const dismissedVersion = ref<string | null>(null);
const updateVersion = computed(() => {
  const update = appStatus.value?.update;
  return update?.state === "available" && update.version !== dismissedVersion.value ? update.version : null;
});
async function openUpdate() {
  dismissedVersion.value = appStatus.value?.update.version ?? null;
  tab.value = "settings";
  await nextTick();
  document.getElementById("app-update")?.focus();
}
const panels = { match: MatchPanel, history: HistoryPanel, players: PlayersPanel, reminders: RemindersPanel, settings: SettingsPanel };

const logLine = computed(() => logStatus(snapshot.value?.log).text);

const apiLine = computed(() => {
  const api = snapshot.value?.api;
  if (!api) return "";
  if (api.inFlight + api.queued > 0) return `正在查询 ${api.inFlight + api.queued} 人`;
  if (api.lastError) return `上次查询失败：${errorNames[api.lastError.kind]}`;
  return "";
});
</script>

<template>
  <div class="shell">
    <nav>
      <div class="brand">BAX</div>
      <button :class="{ active: tab === 'match' }" @click="tab = 'match'">当前对局</button>
      <button :class="{ active: tab === 'history' }" @click="tab = 'history'">比赛记录</button>
      <button :class="{ active: tab === 'players' }" @click="tab = 'players'">玩家</button>
      <button :class="{ active: tab === 'reminders' }" @click="tab = 'reminders'">提醒与计时</button>
      <button :class="{ active: tab === 'settings' }" @click="tab = 'settings'">设置</button>
      <div class="status">
        <button v-if="appStatus?.update?.version" @click="openUpdate">新版本 {{ appStatus.update.version }}</button>
        <div :class="{ error: snapshot?.log.error }">{{ logLine }}</div>
        <div v-if="apiLine">{{ apiLine }}</div>
        <div v-if="snapshot?.archive.pending">{{ snapshot.archive.pending }} 场在等战报</div>
      </div>
    </nav>
    <main>
      <div class="panel-content">
        <KeepAlive include="PlayersPanel,RemindersPanel">
          <component :is="panels[tab]" />
        </KeepAlive>
      </div>
    </main>
    <aside v-if="updateVersion" class="update-toast" aria-label="应用更新">
      <strong role="status">BAX {{ updateVersion }} 可更新</strong>
      <button type="button" aria-label="关闭更新提醒" class="dismiss" @click="dismissedVersion = updateVersion">×</button>
      <span class="hint">当前版本 {{ appStatus?.update.currentVersion }}</span>
      <button type="button" class="primary" @click="openUpdate">查看更新</button>
    </aside>
  </div>
</template>

<style scoped>
.update-toast { position: fixed; z-index: 10; right: 16px; bottom: 16px; max-width: calc(100vw - 32px); box-sizing: border-box;
  width: 280px; display: grid; grid-template-columns: 1fr auto; align-items: center; gap: 6px 16px; padding: 12px 16px;
  background: var(--bax-surface); border: 1px solid var(--bax-border); border-left: 3px solid var(--bax-accent);
  border-radius: var(--bax-radius-sm); box-shadow: 0 6px 24px #0005; }
.dismiss { justify-self: end; padding: 0; width: 28px; height: 28px; background: transparent; border: none; color: var(--bax-muted); font-size: calc(20px * var(--bax-font-scale)); }
.shell {
  display: grid;
  grid-template-columns: calc(168px * var(--bax-font-scale)) minmax(0, 1fr);
  height: 100vh;
}

nav {
  display: flex;
  flex-direction: column;
  gap: calc(4px * var(--bax-density));
  padding: calc(16px * var(--bax-density)) 10px;
  background: var(--bax-nav-bg);
  border-right: 1px solid var(--bax-border);
}

.brand {
  padding: 0 8px 12px;
  font-size: calc(18px * var(--bax-font-scale));
  font-weight: 700;
  letter-spacing: 0.08em;
  color: var(--bax-brand);
}

nav button {
  text-align: left;
  border: none;
  background: transparent;
  color: var(--bax-muted);
}

nav button.active {
  background: var(--bax-nav-active-bg);
  box-shadow: inset 2px 0 0 var(--bax-nav-active-edge);
  color: var(--bax-fg);
}

.status {
  margin-top: auto;
  padding: 0 8px;
  font-size: calc(12px * var(--bax-font-scale));
  color: var(--bax-muted);
}

main {
  overflow: auto;
}

.panel-content {
  padding: calc(20px * var(--bax-density)) calc(24px * var(--bax-density));
}

@media (max-width: 650px) {
  .shell { grid-template-columns: minmax(0, 1fr); grid-template-rows: auto minmax(0, 1fr); }
  nav { flex-direction: row; align-items: center; flex-wrap: wrap; padding: 8px; border-right: 0; border-bottom: 1px solid var(--bax-border); }
  .brand { padding: 0 8px; font-size: calc(16px * var(--bax-font-scale)); }
  nav button { padding: 5px 7px; font-size: calc(12px * var(--bax-font-scale)); }
  nav button.active { box-shadow: inset 0 -2px 0 var(--bax-nav-active-edge); }
  .status { display: none; }
  .panel-content { padding: calc(12px * var(--bax-density)); }
}
</style>
