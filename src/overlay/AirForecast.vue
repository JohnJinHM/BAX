<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { tr } from "../i18n/vue";
import type { AirCandidate, EnemyAirStatus } from "../shared/air";
import AirLineupEditor from "./AirLineupEditor.vue";
import HoverTip from "../shared/HoverTip.vue";
import { shortPlane } from "../shared/air-timers";
import loadoutIndex from "./forecast-loadouts.json";

const props = defineProps<{ forecast: EnemyAirStatus | null; post: boolean; matchKey?: string }>();
const review = ref(false), more = ref(false), moreHelis = ref(false), pinned = ref<number | "nuke" | null>(null);
const editing = ref(false);
const manual = computed(() => {
  const l = props.forecast?.lineup;
  if (!l) return null;
  if (l.enemyCountry) return l.enemyCountry === "us" ? tr("敌方美军") : tr("敌方俄军");
  return l.allyCountry || Object.keys(l.sides).length ? tr("手动分队") : null;
});
const opening = computed(() => !props.post || review.value);
const rows = computed(() => (opening.value ? props.forecast?.opening : props.forecast?.later) ?? []);
const groups = computed(() => {
  const list = [{ heli: false, rows: rows.value, limit: 8, expanded: more.value }];
  if (opening.value && props.forecast?.covered)
    list.push({ heli: true, rows: props.forecast.openingHelicopters ?? [], limit: 3, expanded: moreHelis.value });
  return list.map(g => ({ ...g, visible: g.expanded ? g.rows : g.rows.slice(0, g.limit) }));
});
function toggleList(heli: boolean) {
  const flag = heli ? moreHelis : more;
  flag.value = !flag.value;
  pinned.value = null;
}
watch(() => props.post, () => { review.value = false; });
watch(opening, () => { more.value = moreHelis.value = false; pinned.value = null; });
function toggle(id: number | "nuke") { pinned.value = pinned.value === id ? null : id; }
function range(v: [number, number]) { return v[0] === v[1] ? String(v[0]) : v.join("–"); }
function longRange(flags: number) {
  return [flags & 2 && "R-37", flags & 4 && "AIM-174"].filter(Boolean).join(" / ");
}
const catalog: Readonly<Record<string, readonly number[] | undefined>> = loadoutIndex;
const kits = computed(() => new Map(groups.value.flatMap(g => g.visible.map(r => [r.unitId, r.weapons.map(label => {
  const [slot, flag] = catalog[label.replace(/^\d+×\s*/, "")] ?? [-1, 0];
  const order = g.heli && r.role === 16 && flag === 16 ? 0 : flag & 6 ? 2 : flag || Infinity;
  return { label, slot, arm: flag === 1, order };
}).sort((a, b) => a.order - b.order).slice(0, 2)] as const))));
function heliLabel(role: number) {
  return role === 32 ? tr("鱼鹰") : role === 16 ? tr("对空武直") : role === 64 ? tr("可运兵") : tr("其他直升机");
}
const evidence = computed(() => props.forecast && tr("历史覆盖 {0}/{1} 名对手，合计 {2} 个玩家场次。", props.forecast.covered, props.forecast.opponents, props.forecast.playerGames));
function detail(r: AirCandidate) {
  return [r.name,
    ...(r.weapons.length ? [tr("常见挂载：{0}（{1} 个历史玩家场次）", r.weapons.join(" + "), r.kitGames)] : []),
    tr("此阶段敌队至少出动一架该机型并使用此类挂载的概率：约 {0}%。", r.percent),
    tr("{0} 名对手在 {1} 个历史玩家场次用过。", r.players, r.games),
    ...r.otherLongRange.map(([f,p]) => tr("另见挂载：{0}（约 {1}%）", longRange(f), p || "<5")), evidence.value].filter(Boolean).join("\n");
}
const nukeDetail = computed(() => [tr("按整局出动飞机实际携带的核弹枚数估计，区间取历史模型的第 15–85 百分位。"), evidence.value].filter(Boolean).join("\n"));
const tips = computed(() => pinned.value === null ? [
  ...groups.value.flatMap(g => g.visible.map(r => ({ key: String(r.unitId), title: r.name, detail: detail(r) }))),
  { key: "nuke", title: tr("核弹预估"), detail: nukeDetail.value },
] : []);
const pending = computed(() => !props.forecast ? tr("正在读取历史战报…") : !props.forecast.opponents ? tr("等待敌方名单…")
  : !props.forecast.covered ? (props.forecast.lineup?.enemyCountry ? tr("暂无该阵营的对手历史样本") : tr("暂无这些对手的历史战报")) : tr("该阶段暂无达到展示概率的机型"));
</script>

<template>
  <section class="forecast" :aria-label="tr('空军预测')" @keydown.esc="pinned = null">
    <div class="head">
      <strong>{{ opening ? tr("首波固定翼") : tr("后续战机") }}</strong>
      <button v-if="post" type="button" class="sub air-action" @click="review = !review">{{ review ? tr("返回后续") : tr("回看首波") }}</button>
      <button v-if="matchKey" type="button" class="air-action sub" :aria-expanded="editing" @click="editing = !editing">{{ editing ? tr("收起分队") : manual || tr("调整分队") }}</button>
      <b class="summary num">{{ opening ? (forecast?.openingCount ? tr("约 {0} 架", range(forecast.openingCount)) : "—") : tr("{0} 型候选", rows.length) }}</b>
    </div>
    <AirLineupEditor v-if="editing && matchKey" :key="matchKey" :match-key="matchKey" :forecast="forecast" @done="editing=false" />
    <HoverTip :items="tips" :key="String(opening)"><template #default="{ trigger }">
    <template v-for="g in groups" :key="String(g.heli)">
    <div v-if="g.heli" class="head heli-head"><strong>{{ tr("首波直升机") }}</strong><small>{{ tr("开局 60 秒内") }}</small><b class="summary num">{{ forecast?.openingHelicopterCount ? tr("约 {0} 架", range(forecast.openingHelicopterCount)) : "—" }}</b></div>
    <template v-if="g.rows.length">
      <div class="columns"><span>{{ tr("候选机型") }}</span><span>{{ tr("挂载") }}</span><span>{{ tr("出现概率") }}</span></div>
      <template v-for="r in g.visible" :key="r.unitId">
        <button type="button" class="plane air-action" v-bind="trigger(String(r.unitId))" :aria-expanded="pinned === r.unitId" @click="toggle(r.unitId)">
          <span class="ident"><img alt="" :src="'/unit-icons/' + r.image + '.webp'"><span class="aircraft-name"><b>{{ shortPlane(r.name) }}</b><small v-if="g.heli || r.cost != null" class="cost num">{{ [g.heli ? heliLabel(r.role) : null, r.cost != null ? tr("{0} 分", r.cost) : null].filter(Boolean).join(" · ") }}</small></span></span>
          <span class="loadout">
            <span v-for="(w, i) in kits.get(r.unitId)" :key="w.label" class="weapon" :class="{ arm: w.arm }">
              <i v-if="w.slot >= 0" aria-hidden="true" class="silhouette" :style="{ maskPosition: '0 ' + (-12 * w.slot) + 'px' }"/>
              <span class="weapon-name">{{ w.label }}</span>
              <small v-if="i === 1 && r.weapons.length > 2" class="extra">+{{ r.weapons.length - 2 }}</small>
            </span>
            <span v-if="!r.weapons.length" class="unspecified">—</span>
          </span>
          <strong class="prob num"><small v-if="r.games === 1">†</small>≈{{ r.percent }}%</strong>
        </button>
        <p v-if="pinned === r.unitId" class="detail">{{ detail(r) }}</p>
      </template>
      <button v-if="g.rows.length > g.limit" type="button" class="more air-action" :aria-expanded="g.expanded" @click="toggleList(g.heli)">{{ g.expanded ? tr("收起列表") : tr("另有 {0} 型", g.rows.length - g.limit) }}</button>
    </template>
    <p v-else class="empty">{{ pending }}</p>
    </template>
    <button type="button" class="nuke air-action" :aria-expanded="pinned === 'nuke'" v-bind="trigger('nuke')" @click="toggle('nuke')">
      <span class="rad" aria-hidden="true">☢︎</span><strong>{{ tr("核弹预估") }}</strong><small>{{ tr("整局") }}</small>
      <small v-if="forecast?.covered && forecast.playerGames < 10">{{ tr("样本少") }}</small>
      <b class="summary num">{{ forecast?.nukes ? tr("约 {0} 枚", range(forecast.nukes)) : tr("资料不足") }}</b>
    </button>
    <p v-if="pinned === 'nuke'" class="detail">{{ nukeDetail }}</p>
    </template></HoverTip>
  </section>
</template>

<style scoped>
.forecast { font: 12px/1.35 var(--bax-font); color: var(--bax-fg); padding-top: 3px; }
.forecast button { font: inherit; color: inherit; border: 0; background: none; cursor: pointer; }
.forecast button:focus-visible { outline: 1px solid var(--bax-accent); outline-offset: -1px; }
.head,.nuke { display: flex; align-items: center; gap: 6px; min-height: 20px; }
.heli-head { margin-top: 4px; }.heli-head small { font-size:10px; color:var(--bax-muted); }
.summary,.prob { color: var(--bax-overlay-value); margin-left: auto; font-variant-numeric: tabular-nums; }
.loadout { min-width: 0; display: grid; gap: 1px; }
.weapon { display: flex; align-items: center; gap: 4px; min-width: 0; font-size: 11px; line-height: 14px; }
.weapon.arm { color: #edaa68; }
:global([data-skin="orbital"]) .weapon.arm { color: #994800; }
.weapon i { width: 28px; height: 12px; flex: none; }
.silhouette { background: currentColor; mask: url("/ui-icons/air/forecast-loadouts.png") no-repeat; mask-size: 28px auto; }
.weapon-name,.aircraft-name b,.cost { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.extra,.unspecified { color: var(--bax-muted); font-size: 10px; }.extra { flex: none; }
.columns,.plane { display: grid; grid-template-columns: minmax(0,.85fr) minmax(0,1.3fr) 45px; align-items: center; gap: 4px; }
.columns { font-size: 10px; color: var(--bax-muted); }
.columns,.forecast .plane { padding: 2px; border-bottom: 1px solid var(--bax-divider); }
.columns span:last-child,.prob { text-align: right; }
.forecast .plane { min-height: 25px; width: 100%; text-align: left; border-radius: var(--bax-radius-xs); }
.forecast .plane:hover,.forecast .nuke:hover,.forecast [aria-expanded="true"].plane { background: var(--bax-row-hover); }
.ident { display: flex; align-items: center; gap: 4px; min-width: 0; }
.aircraft-name { min-width: 0; display: grid; }
.ident img { width: 32px; height: 20px; object-fit: contain; flex: none; }
.nuke strong { font-size: 11px; }.cost { color: var(--bax-soft); font-size: 10px; }
.forecast .sub,.forecast .more,.prob small,.nuke small,.empty { color: var(--bax-muted); font-size: 10px; }
.forecast .sub { background: var(--bax-surface-2); border-radius: var(--bax-radius-xs); padding: 2px 4px; }
.forecast .more { display: block; margin-left: auto; padding: 3px; }
.forecast .nuke { width: 100%; border-top: 1px solid var(--bax-border); padding: 3px 2px; }
.rad { font: 16px/1 "Segoe UI Symbol", sans-serif; color: var(--bax-soft); }
.empty,.detail { margin: 0; padding: 4px 2px; }
.detail { white-space: pre-line; color: var(--bax-soft); font-size: 11px; }
</style>
