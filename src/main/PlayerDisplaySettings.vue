<script setup lang="ts">
import { ref } from "vue";
import { commands, errorText, useSnapshot } from "../shared/engine";
import { badgeNames, displayKey, displayPages, shown, type DisplayPage } from "../shared/player-display";

const snapshot = useSnapshot();
const page = ref<DisplayPage>("match");
const failure = ref("");
const badgeHints: Record<string, string> = {
  作: "标出 BAX 作者的游戏账号。",
  挂: "标出战报中出现出兵分或单位冷却超限的玩家。",
  疑: "标出需要结合掉线或单位转交记录判断的出兵分异常。",
  标: "标出有 BATrace 社区标记记录的玩家。",
  远: "标出多场排位中远程火力击杀占比异常的玩家。",
  效: "标出战报中单位击杀效率异常的玩家。",
  小: "标出等级较低且 ELO 较高的玩家。",
  空: "标出符合固定翼补给占比异常条件的玩家。",
  车: "标出本局同队且曾多次一起组队的玩家。",
};

async function toggle(feature: string, event: Event) {
  const input = event.currentTarget as HTMLInputElement;
  const target = page.value;
  input.disabled = true;
  failure.value = "";
  try {
    await commands.setUiSetting(displayKey(target, feature), input.checked);
  } catch (error) {
    input.checked = shown(snapshot.value, target, feature);
    failure.value = errorText(error);
  } finally {
    input.disabled = false;
  }
}
</script>

<template>
  <section class="card">
    <h2>玩家信息显示</h2>
    <div class="display-layout">
      <div class="pages" role="group" aria-label="选择要设置的页面">
        <button v-for="(name, key) in displayPages" :key="key" type="button"
          :aria-pressed="page === key" :title="`设置「${name}」中显示的玩家信息`" @click="page = key">{{ name }}</button>
      </div>
      <div :key="page" class="options">
        <div class="choices">
          <label title="场均出兵价值占比超过兵种 P90 时显示。多项超过时，取占比与该兵种 P90 比值最高的一项。"><input type="checkbox" :checked="shown(snapshot, page, 'unitPreference')" @change="toggle('unitPreference', $event)" /> 单位偏好</label>
          <label title="ABCD± 等级与打法类型（前线 / 综合 / 支援）。根据生涯数据和本地已归档的排位战报，在开局前算出；数据不足时隐藏。"><input type="checkbox" :checked="shown(snapshot, page, 'rating')" @change="toggle('rating', $event)" /> 实力评级</label>
        </div>
        <fieldset v-if="page !== 'history'">
          <legend>玩家标签</legend>
          <div class="choices labels">
            <label v-for="(name, symbol) in badgeNames" :key="symbol" :title="badgeHints[symbol]"><input type="checkbox" :checked="shown(snapshot, page, symbol)" @change="toggle(symbol, $event)" /> {{ symbol }} · {{ name }}</label>
          </div>
        </fieldset>
      </div>
    </div>
    <p v-if="failure" class="error" role="alert">{{ failure }}</p>
  </section>
</template>

<style scoped>
.display-layout { display: grid; grid-template-columns: max-content minmax(0, 1fr); gap: clamp(10px, 2vw, 24px); }
.pages { display: flex; flex-direction: column; gap: 3px; padding-right: 8px; border-right: 1px solid var(--bax-border); }
.pages button { text-align: left; color: var(--bax-muted); background: transparent; border-color: transparent; }
.pages button[aria-pressed="true"] { color: var(--bax-fg); background: var(--bax-selected-bg); box-shadow: inset 2px 0 var(--bax-selected-edge); }
.choices { display: flex; flex-wrap: wrap; gap: 4px 20px; }
label { display: inline-flex; align-items: center; gap: 5px; min-height: 28px; }
input { accent-color: var(--bax-accent); }
fieldset { border: 0; border-top: 1px solid var(--bax-border); margin: 12px 0 0; padding: 8px 0 0; }
legend { color: var(--bax-muted); padding-right: 8px; }
.labels { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(145px, 100%), 1fr)); }
</style>
