<script setup lang="ts">
import { ref } from "vue";
import { commands, errorText } from "../shared/engine";
import { allySlots, enemySlots, type PlayerColorSlot } from "../shared/report-player-colors";
import { useReportPalette } from "./report-chart";

const { overrides, palette } = useReportPalette();
const groups = [
  { name: "本方", slots: ["self", ...allySlots] as const },
  { name: "敌方", slots: enemySlots },
];
function label(slot: PlayerColorSlot) {
  return slot === "self" ? "本机玩家" : (slot.startsWith("ally") ? "队友 " : "敌方 ") + slot.slice(-1);
}
const saving = ref(false);
const failure = ref("");
async function save(slot?: PlayerColorSlot, event?: Event) {
  if (saving.value) return;
  const values = slot && event ? { ...overrides.value, [slot]: (event.target as HTMLInputElement).value } : {};
  saving.value = true;
  try {
    await commands.setUiSetting("ui.reportPlayerColors", values);
    failure.value = "";
  } catch (e) {
    failure.value = errorText(e);
    if (slot && event) (event.target as HTMLInputElement).value = palette.value[slot];
  } finally { saving.value = false; }
}
</script>
<template>
  <section class="card" aria-labelledby="report-player-colors">
    <header><h2 id="report-player-colors">比赛记录玩家配色</h2>
      <button type="button" :disabled="saving || !Object.keys(overrides).length" @click="save()">恢复默认配色</button></header>
    <p class="hint">每队按玩家 ID 顺序分配颜色。本机未参战时，以当前查看的玩家所在队为本方，无玩家视角时以 Alpha 为本方。</p>
    <div class="palette">
      <fieldset v-for="group in groups" :key="group.name" :disabled="saving">
        <legend>{{ group.name }}</legend>
        <label v-for="slot in group.slots" :key="slot">{{ label(slot) }}
          <input type="color" :aria-label="label(slot)+'颜色'" :value="palette[slot]" @change="save(slot, $event)" />
        </label>
      </fieldset>
    </div>
    <p v-if="failure" class="error" role="alert">{{ failure }}</p>
  </section>
</template>
<style scoped>
header,.palette,label { display:flex; align-items:center; }
header { justify-content:space-between; gap:12px; flex-wrap:wrap; } h2 { margin:0; }
.palette { align-items:flex-start; gap:clamp(16px,4vw,48px); flex-wrap:wrap; }
fieldset { flex:1 1 180px; max-width:300px; border:0; padding:0; margin:0; min-width:0; }
legend { color:var(--bax-soft); margin-bottom:4px; }
label { justify-content:space-between; gap:12px; padding:3px 0; border-top:1px solid var(--bax-divider); }
input[type=color] { cursor:pointer; width:62px; height:28px; padding:2px; background:var(--bax-surface-2); border:1px solid var(--bax-faint); border-radius:var(--bax-radius-xs); }
</style>
