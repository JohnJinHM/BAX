<script setup lang="ts">
import { nextTick, onMounted, onUnmounted, ref, shallowRef, watch } from "vue";
import { displayLabel, locale, tr } from "../i18n/vue";
import { commands, errorText, useAppStatus, type SpecialNotice } from "../shared/engine";

const status = useAppStatus();
const dialog = ref<HTMLDialogElement>();
const shown = shallowRef<SpecialNotice>();
const failure = ref("");
const marking = ref(false);
let marked = "";
async function mark() {
  const id = shown.value?.id;
  if (!id || marking.value || marked === id) return;
  marking.value = true;
  try { await commands.noticePresented(id); marked = id; failure.value = ""; }
  catch (e) { failure.value = errorText(e); }
  finally { marking.value = false; }
}
async function present() {
  const next = status.value?.notice;
  if (!next || next.id === marked || shown.value || document.hidden || !dialog.value) return;
  shown.value = next;
  failure.value = "";
  await nextTick();
  if (!dialog.value || document.hidden || status.value?.notice?.id !== next.id) { shown.value = undefined; return; }
  dialog.value.showModal();
  void mark();
}
async function dismiss() {
  if (marking.value) return;
  if (failure.value) await mark();
  dialog.value?.close();
  shown.value = undefined;
  if (!failure.value) void present();
}
watch(() => status.value?.notice, present);
onMounted(() => { void present(); document.addEventListener("visibilitychange", present); });
onUnmounted(() => document.removeEventListener("visibilitychange", present));
</script>

<template>
  <dialog ref="dialog" class="special-notice" aria-labelledby="special-title" @cancel.prevent="dismiss">
    <template v-if="shown">
      <small>{{ tr("BAX 公告") }}</small>
      <h2 id="special-title">{{ shown.kind === 'release' ? displayLabel(shown.title) : tr("已收录玩家的封禁状态有变化") }}</h2>
      <p v-if="shown.kind === 'release'">{{ displayLabel(shown.text) }}</p>
      <template v-else>
        <p>{{ tr("以下玩家新出现在 BATrace 公开封禁榜。") }}</p>
        <ul>
          <li v-for="[id, name] in shown.players" :key="id"><bdi>{{ name }}</bdi> <code>#{{ id }}</code></li>
        </ul>
        <p class="hint">{{ tr("本机检查时间：{0}", new Date(shown.checkedAt * 1000).toLocaleString(locale)) }}</p>
      </template>
      <p v-if="failure" role="alert">{{ tr("保存公告已读状态失败。") }}</p>
      <footer><button class="primary" type="button" autofocus :disabled="marking" @click="dismiss">{{ tr("知道了") }}</button></footer>
    </template>
  </dialog>
</template>

<style scoped>
.special-notice { box-sizing:border-box; width:min(29rem, calc(100vw - 32px)); max-height:80vh; overflow:auto; padding:22px; background:var(--bax-surface); color:var(--bax-fg); border:1px solid var(--bax-border); border-top:3px solid var(--bax-accent); border-radius:var(--bax-radius-sm); box-shadow:0 12px 48px #0005; }
dialog::backdrop { background:#0007; }
small, code, .hint { color:var(--bax-muted); }
h2 { margin:8px 0; }
p, ul { line-height:1.55; overflow-wrap:anywhere; }
ul { max-height:32vh; overflow:auto; padding-inline-start:1.35em; }
footer { display:flex; justify-content:flex-end; margin-top:18px; }
</style>
