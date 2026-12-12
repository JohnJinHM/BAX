<script setup lang="ts">
import { tr } from "../i18n/vue";
import { computed, nextTick, onMounted, ref, shallowRef } from "vue";
import { commands, errorText, useSnapshot, type RadarDistributions } from "../shared/engine";
import { useRadarBaselines } from "../shared/settings";
import { calibratedAxes, calibratedPercentiles, combatAxes, preferenceAxes, radarFieldKey, validRadarAxis, writeRadarAxis, type RadarAxis, type RadarField } from "../shared/player-analysis";
import RadarDistributionCurve from "./RadarDistributionCurve.vue";

const groups = [{ get title() { return tr("作战效能"); }, axes: combatAxes }, { get title() { return tr("单位偏好"); }, axes: preferenceAxes }];
const defaults = [...combatAxes, ...preferenceAxes];
const columns = [
  { field: "low", get label() { return selected.value.lowerIsBetter ? tr("外圈（低损失）") : tr("低值"); } }, { field: "median", get label() { return tr("参考线"); } }, { field: "base", get label() { return selected.value.lowerIsBetter ? tr("中心（高损失）") : tr("高值门槛"); } },
] as const;
const saved = useRadarBaselines(useSnapshot());
const current = computed(() => Object.fromEntries(calibratedAxes(defaults, saved.value).map(a => [a.key, a])));
const edits = ref<Record<string, string | number>>({});
const selectedKey = ref("recon");
const selected = computed(() => defaults.find(a => a.key === selectedKey.value)!);
const group = computed(() => selected.value.symbol ? groups[1] : groups[0]);
const busy = ref(false);
const calibrating = ref(false);
const message = ref("");
const failed = ref(false);
const expanded = ref(false);
const distributions = shallowRef<RadarDistributions>();
const loading = ref(false);
const loadError = ref("");
const sample = computed(() => distributions.value?.[selectedKey.value]);
async function loadArchive() {
  if (loading.value) return;
  loading.value = true;
  if (!calibrating.value) { message.value = ""; failed.value = false; }
  loadError.value = "";
  try {
    const next = await commands.radarDistributions();
    distributions.value = next;
    return next;
  }
  catch (error) { loadError.value = errorText(error); }
  finally { loading.value = false; }
}
async function autoCalibrate() {
  if (busy.value || loading.value) return;
  calibrating.value = true;
  failed.value = false;
  message.value = tr("正在读取本机战报并校准…");
  const next = await loadArchive();
  calibrating.value = false;
  if (!next) {
    failed.value = true;
    message.value = tr("读取本机分布失败：{0}", loadError.value);
    return;
  }
  let modified = 0;
  const skipped: string[] = [];
  const updated = { ...edits.value };
  for (const axis of defaults) {
    const draft = calibratedPercentiles(axis, next[axis.key]?.values ?? []);
    if (!draft) {
      skipped.push(axis.label);
      continue;
    }
    if (columns.some(({ field }) => draft[field] !== drafts.value[axis.key][field])) modified++;
    for (const { field } of columns) updated[radarFieldKey(axis, field)] = draft[field];
  }
  const count = defaults.length - skipped.length;
  if (!count) {
    message.value = tr("暂无足够的本机样本用于自动校准。");
    return;
  }
  edits.value = updated;
  const summary = modified
    ? tr("已校准 {0}/{1} 项，更新了 {2} 项。", count, defaults.length, modified)
    : tr("已校准 {0}/{1} 项，数值未变化。", count, defaults.length);
  message.value = summary + (changed.value ? tr("点击「保存基准」生效。") : tr("与已保存基准一致。"))
    + (skipped.length ? tr("样本不足或分位点重合，已跳过：{0}。", skipped.join(tr("、"))) : "");
}
function toggleExpanded() {
  expanded.value = !expanded.value;
  if (expanded.value && !distributions.value) void loadArchive();
}
onMounted(async () => {
  if (location.hash === "#radar-heading") {
    await nextTick();
    document.getElementById("radar-heading")?.closest("section")?.scrollIntoView({ block: "start" });
  }
});

const rounded = (value: number) => Number(value.toFixed(2));
function inputValue(axis: RadarAxis, field: RadarField) {
  const value = current.value[axis.key][field];
  // Always show a precision that can be entered back while retaining the exact sample default.
  return edits.value[radarFieldKey(axis, field)] ?? (value === axis[field] ? rounded(value) : value);
}
function numeric(axis: RadarAxis, field: RadarField) {
  const text = edits.value[radarFieldKey(axis, field)];
  if (text == null) return current.value[axis.key][field];
  if (typeof text === "number") return text;
  if (!text.trim()) return NaN;
  const value = Number(text);
  if (value === rounded(axis[field])) return axis[field];
  return value;
}
const drafts = computed(() => Object.fromEntries(defaults.map(axis => {
  const low = numeric(axis, "low"), base = numeric(axis, "base");
  let median = numeric(axis, "median");
  // The displayed endpoints can be rounded a few thousandths outside the measured bounds.
  if (typeof edits.value[radarFieldKey(axis,"median")] === "string" && Number.isFinite(median)) {
    if (median === rounded(low)) median = low;
    else if (median === rounded(base)) median = base;
  }
  return [axis.key, { ...axis, low, median, base }];
})));
const draft = computed(() => drafts.value[selectedKey.value]);
const changedAxes = computed(() => defaults.filter(a => columns.some(({ field }) =>
  drafts.value[a.key][field] !== current.value[a.key][field])));
const changed = computed(() => changedAxes.value.length > 0);
const invalidAxes = computed(() => defaults.filter(a => !validRadarAxis(drafts.value[a.key])));
const canReset = computed(() => changed.value || defaults.some(a => columns.some(({field}) =>
  radarFieldKey(a,field) in saved.value)));
function edit(field: RadarField, text: string) {
  edits.value[radarFieldKey(selected.value,field)] = text;
  message.value = "";
}
function restoreSelected() {
  for (const {field} of columns) {
    edit(field, String(rounded(selected.value[field])));
  }
}
async function persist(reset: boolean) {
  if (busy.value || loading.value || (!reset && (invalidAxes.value.length || !changed.value))) return;
  const values = { ...saved.value };
  for (const axis of defaults) writeRadarAxis(values, axis, reset ? axis : drafts.value[axis.key]);
  busy.value = true;
  try {
    await commands.setUiSetting("ui.radarBaselines", values);
    edits.value = {};
    failed.value = false;
    message.value = reset ? tr("已恢复全部默认基准") : tr("已保存雷达图基准");
  } catch (error) {
    failed.value = true;
    message.value = errorText(error);
  } finally { busy.value = false; }
}
</script>

<template>
  <section class="card radar-settings" aria-labelledby="radar-heading">
    <header class="radar-header">
      <h2 id="radar-heading">{{ tr("玩家雷达图基准") }}</h2>
      <button type="button" :aria-expanded="expanded" :aria-controls="expanded ? 'radar-baseline-panel' : undefined"
        aria-labelledby="radar-disclosure-label radar-heading" @click="toggleExpanded">
        <span id="radar-disclosure-label">{{ expanded ? tr("收起") : tr("展开") }}</span>
        <span class="chevron" aria-hidden="true"></span>
      </button>
    </header>
    <div v-if="expanded" id="radar-baseline-panel">
      <div class="switches">
        <div class="groups" role="group" :aria-label="tr('雷达图类型')">
          <button v-for="g in groups" :key="g.title" type="button" :aria-pressed="group === g"
            @click="group !== g && (selectedKey = g.axes[0].key)">{{ g.title }}</button>
        </div>
        <button type="button" class="refresh" :disabled="busy || loading" @click="loadArchive">{{ loading ? tr("正在读取…") : tr("刷新本机分布") }}</button>
      </div>
      <div class="axes" role="group" :aria-label="tr('{0}指标', group.title)">
        <button v-for="axis in group.axes" :key="axis.key" type="button" :aria-pressed="selectedKey===axis.key"
          :class="{ modified: changedAxes.includes(axis) }" @click="selectedKey=axis.key">{{ axis.label }}</button>
      </div>
      <form @submit.prevent="persist(false)">
        <div class="workspace">
          <div class="plot">
            <p v-if="loadError && !failed" class="error" role="status">{{ tr("读取本机分布失败：{0}", loadError) }}</p>
            <RadarDistributionCurve v-if="sample?.values.length" :key="selectedKey" :axis="selected" :draft="draft"
              :sample="sample" :disabled="busy || calibrating" @adjust="(field, value) => edit(field,String(value))" />
            <p v-else-if="!loadError" class="hint empty" role="status">{{ loading ? tr("正在统计本机排位战报…") : tr("本机暂无该指标的有效排位战报。") }}</p>
          </div>
          <fieldset :disabled="busy || calibrating">
            <legend>{{ tr("{0}基准", selected.label) }} <small>{{ selected.unit }}</small></legend>
            <p v-if="selected.lowerIsBetter" class="hint">{{ tr("损失越少越靠外：低值在外圈，高值在中心。") }}</p>
            <label v-for="col in columns" :key="col.field">
              <span>{{ col.label }}</span>
              <input type="number" required step="any" inputmode="decimal"
                min="0" :max="selected.unit==='%' ? 100 : undefined" :aria-label="group.title+' · '+selected.label+' · '+col.label"
                :aria-invalid="!validRadarAxis(draft)" :aria-describedby="!validRadarAxis(draft) ? 'radar-range-error' : undefined"
                :value="inputValue(selected,col.field)" @input="edit(col.field,($event.target as HTMLInputElement).value)" />
            </label>
            <p v-if="!validRadarAxis(draft)" id="radar-range-error" class="error" role="status">{{ tr("低值须 ≥ 0，高值须大于低值，参考线须在两者之间{0}。", selected.unit==='%' ? tr("，百分比上限为 100%") : '') }}</p>
            <p class="hint default-values">{{ tr("默认 P10 / P50 / P90") }}<br><b>{{ rounded(selected.low) }} / {{ rounded(selected.median) }} / {{ rounded(selected.base) }}</b> {{ (selected.key === 'destructionPer45' || selected.lowerIsBetter) ? tr("· 本机与外部随机排位（至少 15 分钟）") : tr("· 样本 {0}", selected.key==='recon' ? 'B' : 'A') }}</p>
            <button type="button" class="reset-axis" :disabled="columns.every(c => draft[c.field]===selected[c.field])" @click="restoreSelected">{{ tr("还原此轴") }}</button>
          </fieldset>
        </div>
        <p class="hint note">{{ tr("每名玩家按有效排位取场均。拖动三条线上的圆点可预览{0}。", selected.symbol ? tr("，保存后的高值门槛也用于单位偏好标签") : '') }}</p>
        <div class="actions">
          <button class="primary" type="submit" :disabled="busy || loading || !changed || !!invalidAxes.length">{{ tr("保存基准") }}</button>
          <button type="button" :disabled="busy || loading" @click="autoCalibrate" :aria-busy="calibrating">
            {{ calibrating ? tr("校准中…") : tr("自动校准") }}
          </button>
          <button type="button" :disabled="busy || loading || !canReset" @click="persist(true)">{{ tr("全部恢复默认") }}</button>
        </div>
        <div class="feedback" role="status" aria-live="polite">
          <p v-if="message" :class="failed ? 'error' : 'result'">{{ message }}</p>
          <p v-if="invalidAxes.length" class="error">{{ tr("请检查{0}。", invalidAxes.map(a=>a.label).join(tr("、"))) }}</p>
          <p v-else-if="changed && !message" class="hint">{{ tr("有未保存的更改") }}</p>
        </div>
      </form>
    </div>
  </section>
</template>

<style scoped>
.radar-settings { container-type:inline-size; font-variant-numeric:tabular-nums; }
.radar-header { display:flex; align-items:center; justify-content:space-between; gap:12px; }
.radar-header h2 { margin:0; }
.radar-header button { display:inline-flex; align-items:center; gap:8px; }
.chevron { width:.5em; height:.5em; border:solid currentColor; border-width:0 1.5px 1.5px 0; transform:translateY(-.12em) rotate(45deg); }
[aria-expanded=true] .chevron { transform:translateY(.12em) rotate(225deg); }
#radar-baseline-panel { margin-top:calc(12px * var(--bax-density)); }
.switches,.groups,.axes,.actions { display:flex; align-items:center; gap:8px; flex-wrap:wrap; }
.switches { justify-content:space-between; padding-bottom:10px; border-bottom:1px solid var(--bax-border); }
.groups { gap:3px; }
.groups button[aria-pressed=true] { color:var(--bax-accent-text); border-color:var(--bax-accent); background:var(--bax-selected-bg); }
.axes { margin:10px 0 16px; gap:4px; }
.axes button { padding:4px 10px; color:var(--bax-muted); background:transparent; border-color:transparent; }
.axes button[aria-pressed=true] { color:var(--bax-fg); border-color:var(--bax-border); background:var(--bax-surface-2); }
.workspace { display:grid; grid-template-columns:minmax(0,1fr) 14em; gap:24px; }
.plot { min-width:0; }
.empty { display:grid; min-height:145px; place-content:center; border:1px dashed var(--bax-border); }
fieldset { border:0; border-left:1px solid var(--bax-border); margin:0; padding:0 0 0 18px; min-width:0; }
legend { float:left; width:100%; padding:0; margin-bottom:10px; font-weight:600; }
legend small { color:var(--bax-muted); font-weight:400; }
label { clear:both; display:grid; grid-template-columns:1fr minmax(0,6.25em); align-items:center; gap:8px; margin-bottom:6px; }
input { text-align:right; font:inherit; font-variant-numeric:tabular-nums; }
input { min-width:0; width:100%; padding:4px 8px; min-height:30px; border:1px solid var(--bax-border); border-radius:var(--bax-radius-sm); background:var(--bax-surface-2); color:var(--bax-fg); }
input:focus-visible { outline:2px solid var(--bax-accent); outline-offset:1px; }
input[aria-invalid=true] { border-color:var(--bax-bad); }
input::-webkit-inner-spin-button { appearance:none; }
.default-values { margin:12px 0 6px; line-height:1.65; }
.default-values b { font-weight:500; color:var(--bax-fg); }
.reset-axis,.refresh { font-size:calc(12px * var(--bax-font-scale)); }
.note { margin:14px 0 10px; }
.axes .modified::after { content:""; display:inline-block; vertical-align:middle; margin-left:5px;
  width:6px; height:6px; border-radius:50%; background:var(--bax-accent); }
.feedback { min-height:2.5em; }
.feedback p { margin:8px 0 0; line-height:1.6; }
.feedback .result { padding:6px 10px; background:var(--bax-selected-bg); border-left:3px solid var(--bax-accent); }
.actions { padding-top:10px; border-top:1px solid var(--bax-border); }
@container(max-width:42em) {
  .workspace { grid-template-columns:minmax(0,1fr); gap:14px; }
  fieldset { border-left:0; padding:12px 0 0; border-top:1px solid var(--bax-border); display:grid; grid-template-columns:repeat(3,minmax(0,1fr)); gap:6px 12px; }
  legend { float:none; grid-column:1/-1; margin:0; }
  label { display:flex; flex-direction:column; align-items:stretch; gap:4px; margin:0; }
  .default-values,fieldset .error { grid-column:1/-1; margin:2px 0; }
  .reset-axis { justify-self:start; grid-column:1/-1; }
}
</style>
