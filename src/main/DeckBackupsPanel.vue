<script setup lang="ts">
import { computed, nextTick, ref, watch } from "vue";
import { locale, tr } from "../i18n/vue";
import {
  commands, errorText, useAppStatus,
  type DeckAction, type DeckListing, type DeckSide,
} from "../shared/engine";

type Pending = Exclude<DeckAction, { type: "list" | "open" }>;
const sides = ["decks", "backups"] as const;
const status = useAppStatus();
const lastAuto = computed(() => status.value?.deckBackup);
const listing = ref<DeckListing>();
const checked = ref<Record<DeckSide, string[]>>({ decks: [], backups: [] });
const busy = ref(false);
let refreshAfter = false;
const error = ref("");
const message = ref("");
const pending = ref<Pending>();
const dialog = ref<HTMLDialogElement>();
const nameField = ref<HTMLInputElement>();
const dates = computed(() => new Intl.DateTimeFormat(locale.value, {
  month: "2-digit", day: "2-digit", hour: "2-digit", minute: "2-digit", hourCycle: "h23",
}));
const columns = computed(() => sides.map(side => {
  const files = listing.value?.[side] ?? [];
  const names = new Set(checked.value[side]);
  const decks = side === "decks";
  return {
    side, files, decks, selected: files.filter(f => names.has(f.name)),
    title: decks ? tr("前线卡组") : tr("后勤仓库"),
    folder: decks ? tr("打开卡组目录") : tr("打开备份目录"),
    path: decks ? listing.value?.decksDir : listing.value?.backupsDir,
  };
}));

function selectAll(side: DeckSide, event: Event) {
  checked.value[side] = (event.target as HTMLInputElement).checked
    ? listing.value?.[side].map(f => f.name) ?? [] : [];
}

const promptTitle = computed(() => {
  switch (pending.value?.type) {
    case "backup": return tr("备份 {0} 个卡组", pending.value.files.length);
    case "rename": return pending.value.side === "decks" ? tr("重命名卡组") : tr("重命名卡包");
    case "restore": return tr("恢复卡组");
    case "trash": return tr("移入回收站");
  }
});
const confirmLabel = computed(() => {
  switch (pending.value?.type) {
    case "backup": return tr("确认备份");
    case "rename": return tr("保存");
    case "restore": return tr("确认恢复");
    case "trash": return tr("确认删除");
  }
});

async function ask(action: Pending) {
  message.value = error.value = "";
  pending.value = action;
  await nextTick();
  dialog.value?.showModal();
  nameField.value?.focus();
  nameField.value?.select();
}

function dismiss() {
  dialog.value?.close();
  pending.value = undefined;
  error.value = "";
}

async function run(action: DeckAction) {
  if (busy.value) {
    if (action.type === "list") refreshAfter = true;
    return;
  }
  busy.value = true;
  if (action.type !== "list" || !pending.value) message.value = error.value = "";
  try {
    const data = await commands.deckBackups(action);
    for (const side of sides) {
      // 同名自动包可能已经轮换，不能把上一次的勾选套到新文件上。
      const previous = new Map(listing.value?.[side].map(file => [file.name, file.modified]));
      const selected = new Set(checked.value[side]);
      checked.value[side] = data[side]
        .filter(file => selected.has(file.name) && previous.get(file.name) === file.modified)
        .map(file => file.name);
    }
    listing.value = data;
    switch (action.type) {
      case "backup":
        if (data.saved) {
          checked.value.backups = [data.saved];
          message.value = tr("已备份 {0} 个卡组至 {1}", action.files.length, data.saved);
        }
        break;
      case "rename":
        if (data.saved) {
          checked.value[action.side] = [data.saved];
          message.value = tr("已重命名为 {0}", data.saved);
        }
        break;
      case "trash": message.value = tr("已将 {0} 个文件移入回收站。", action.files.length); break;
      case "restore": message.value = tr("已恢复 {0} 个卡组。", data.restored); break;
      case "open": message.value = action.side === "decks" ? data.decksDir : data.backupsDir; break;
    }
    if (action.type !== "list") dismiss();
  } catch (e) {
    error.value = errorText(e);
  } finally {
    busy.value = false;
    if (refreshAfter) {
      refreshAfter = false;
      void run({ type: "list" });
    }
  }
}

watch(() => lastAuto.value?.matchId, () => void run({ type: "list" }), { immediate: true });
</script>

<template>
  <section class="deck-manager" :aria-label="tr('卡组备份与恢复')" :aria-busy="busy">
    <header class="row intro">
      <div>
        <h2>{{ tr("卡组备份与恢复") }}</h2>
        <p class="hint">{{ tr("确认参战后自动备份全部卡组，保留最近两局。自动卡包改名后可长期保留。") }}</p>
      </div>
      <button :disabled="busy" @click="run({ type: 'list' })">{{ tr("刷新列表") }}</button>
    </header>
    <p v-if="message" class="feedback ok" role="status">{{ message }}</p>
    <p v-if="error && !pending" class="feedback error" role="alert">{{ error }}</p>
    <p v-else-if="lastAuto?.error" class="feedback error">{{ tr("上次自动备份失败：{0}", errorText(lastAuto.error)) }}</p>

    <div class="columns">
      <section v-for="c in columns" :key="c.side" class="card column" :aria-label="c.title">
        <header class="row">
          <h2>{{ c.title }} <span class="num">{{ c.files.length }}</span></h2>
          <button class="folder" :title="c.path" :disabled="busy || !listing" @click="run({ type: 'open', side: c.side })">
            <svg aria-hidden="true" viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round">
              <path d="M2 19V5a1 1 0 0 1 1-1h6l3 3h8a1 1 0 0 1 1 1v3M2 19h18l2-8H5z" />
            </svg>
            {{ c.folder }}
          </button>
        </header>
        <div class="row tools">
          <label>
            <input type="checkbox" :disabled="busy || !c.files.length"
              :checked="!!c.files.length && c.selected.length === c.files.length"
              :indeterminate="!!c.selected.length && c.selected.length < c.files.length"
              @change="selectAll(c.side, $event)" />
            {{ tr("全选") }}
          </label>
          <span v-if="c.selected.length" class="hint num">{{ tr("已选 {0}", c.selected.length) }}</span>
          <button :disabled="busy || c.selected.length !== 1"
            @click="ask({ type: 'rename', side: c.side, file: c.selected[0], name: c.selected[0].name.slice(0, -4) })">{{ tr("重命名") }}</button>
          <button class="delete" :disabled="busy || !c.selected.length"
            @click="ask({ type: 'trash', side: c.side, files: c.selected })">{{ tr("删除所选") }}</button>
        </div>
        <div class="file-list">
          <p v-if="!c.files.length" class="empty hint">
            {{ busy ? tr("正在读取…") : c.decks ? tr("暂无卡组。") : tr("暂无卡包。") }}
          </p>
          <label v-for="file in c.files" :key="file.name" class="file" :title="file.name">
            <input v-model="checked[c.side]" type="checkbox" :value="file.name" :aria-label="file.name" :disabled="busy" />
            <span class="name">{{ file.name }}</span>
            <small v-if="file.automatic" class="auto">{{ tr("自动") }}</small>
            <time class="num" :title="new Date(file.modified).toLocaleString(locale)">{{ dates.format(file.modified) }}</time>
          </label>
        </div>
        <footer v-if="c.decks" class="row">
          <button class="primary" :disabled="busy || !c.selected.length"
            @click="ask({ type: 'backup', files: c.selected, name: '' })">{{ tr("备份选中") }}</button>
          <button :disabled="busy || !c.files.length" @click="ask({ type: 'backup', files: c.files, name: '' })">{{ tr("备份全部") }}</button>
        </footer>
        <footer v-else class="row">
          <button class="primary" :disabled="busy || c.selected.length !== 1"
            @click="ask({ type: 'restore', file: c.selected[0] })">{{ tr("恢复卡组") }}</button>
          <span class="hint">{{ c.selected.length > 1 ? tr("每次只能恢复一个卡包。") : tr("仅覆盖同名卡组。") }}</span>
        </footer>
      </section>
    </div>
    <dialog ref="dialog" aria-labelledby="deck-dialog-title" @cancel.prevent="!busy && dismiss()">
      <form v-if="pending" @submit.prevent="run(pending)">
        <h2 id="deck-dialog-title">{{ promptTitle }}</h2>
        <p v-if="pending.type === 'restore'">{{ tr("从「{0}」恢复？只覆盖同名卡组，覆盖前会把其中有效的原卡组另存为「恢复前」卡包。", pending.file.name) }}</p>
        <template v-else-if="pending.type === 'trash'">
          <p>{{ pending.side === "decks" ? tr("将以下 {0} 个游戏卡组移入回收站？", pending.files.length)
            : tr("将以下 {0} 个备份移入回收站？", pending.files.length) }}</p>
          <ul><li v-for="file in pending.files" :key="file.name">{{ file.name }}</li></ul>
        </template>
        <template v-else>
          <p v-if="pending.type === 'rename' && pending.file.automatic" class="hint">{{ tr("改名后将保留此包，下局会创建新的自动备份。") }}</p>
          <label class="field">
            {{ pending.type === "backup" ? tr("备份包名称") : tr("新名称") }}
            <span class="filename">
              <input ref="nameField" v-model="pending.name" type="text" :disabled="busy" :required="pending.type === 'rename'"
                :placeholder="pending.type === 'backup' ? tr('留空使用用户名和时间') : ''" maxlength="251" />
              <span class="hint">{{ pending.type === "rename" && pending.side === "decks" ? ".dek" : ".zip" }}</span>
            </span>
          </label>
        </template>
        <p v-if="error" class="error" role="alert">{{ error }}</p>
        <div class="row actions">
          <button type="button" autofocus :disabled="busy" @click="dismiss">{{ tr("取消操作") }}</button>
          <button type="submit" :class="pending.type === 'trash' ? 'danger' : 'primary'"
            :disabled="busy || (pending.type === 'rename' && !pending.name.trim())">{{ confirmLabel }}</button>
        </div>
      </form>
    </dialog>
  </section>
</template>

<style scoped>
.intro { justify-content: space-between; margin-bottom: 16px; }
.intro > div { flex: 1 1 18rem; }
.intro h2 { margin: 0 0 4px; font-size: 1.2em; }
p { margin: 0; overflow-wrap: anywhere; }
.feedback { margin-bottom: 10px; }
.columns { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 14px; counter-reset: bax-section; }
.column { min-width: 0; display: flex; flex-direction: column; }
.column header { justify-content: space-between; margin-bottom: 12px; }
.column h2 { margin: 0; }
.column h2 span { margin-inline-start: 3px; color: var(--bax-muted); font-size: .85em; font-weight: 500; }
.folder, .tools button { padding: 3px 6px; font-size: .9em; }
.folder { display: inline-flex; align-items: center; gap: 5px; }
.tools { padding: 6px; border-block: 1px solid var(--bax-border); background: var(--bax-surface-2); }
.tools button { border-color: transparent; background: transparent; }
.tools button:first-of-type { margin-inline-start: auto; }
.tools button:not(:disabled):hover { border-color: var(--bax-border); background: var(--bax-surface); }
.delete:not(:disabled) { color: var(--bax-bad); }
.tools label, .file { display: flex; align-items: center; gap: 8px; cursor: pointer; }
input[type=checkbox] { margin: 0; width: 1em; height: 1em; flex: none; }
.file-list { flex: 1 0 auto; height: clamp(15em, 100dvh - 320px, 38em); overflow: auto; }
.file { padding: 8px 6px; border-bottom: 1px solid var(--bax-border); min-height: 2.7em; }
.file:hover { background: var(--bax-row-hover); }
.file:has(:checked) { background: color-mix(in srgb, var(--bax-accent) 10%, transparent); }
.name { min-width: 0; overflow-wrap: anywhere; }
time { margin-inline-start: auto; white-space: nowrap; font-size: .81em; color: var(--bax-muted); }
.auto { font-size: .8em; color: var(--bax-accent); white-space: nowrap; }
footer { padding-top: 12px; border-top: 1px solid var(--bax-border); }
footer .hint { flex: 1 1 8em; }
dialog {
  color: var(--bax-fg); background: var(--bax-surface); border: 1px solid var(--bax-border);
  width: min(28rem, 92vw); padding: 20px; border-radius: var(--bax-radius); box-shadow: 0 12px 40px #0004;
}
dialog::backdrop { background: #0007; }
dialog ul { padding-inline-start: 1.5em; max-height: 34vh; overflow: auto; overflow-wrap: anywhere; }
.field { display: grid; gap: 6px; margin-top: 10px; }
.filename { display: flex; align-items: center; gap: 6px; }
.filename input { flex: 1; min-width: 0; }
dialog .error { margin-top: 8px; }
.actions { justify-content: flex-end; margin-top: 20px; }
.danger { color: var(--bax-bad); border-color: currentColor; }
@container style(--bax-masthead: flex) or style(--bax-masthead: grid) {
  .intro h2 { display: none; }
  .file-list { height: clamp(12em, 100dvh - 356px, 38em); }
}
@container workspace (max-width: 49rem) {
  .column { padding: calc(10px * var(--bax-density)); }
  .file { display: grid; grid-template-columns: auto minmax(0, 1fr) auto; row-gap: 0; }
  .file input { grid-row: span 2; }
  time { grid-column: 2 / -1; margin: 0; }
  .tools { gap: 3px; padding-inline: 4px; }
  .tools label { gap: 4px; font-size: .9em; }
  .tools button { padding-inline: 3px; }
  footer button { padding-inline: 5px; }
}
@container workspace (max-width: 38rem) {
  .columns { grid-template-columns: minmax(0, 1fr); }
  .file-list { height: 16em; }
}
</style>
