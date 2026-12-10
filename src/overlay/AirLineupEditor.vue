<script setup lang="ts">
import { computed, onUnmounted, ref, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { tr } from "../i18n/vue";
import { useSnapshot } from "../shared/engine";
import type { EnemyAirStatus } from "../shared/air";
import { autoLineup, copyLineup, type AirCountry, type AirSide } from "../shared/air-lineup";

const props = defineProps<{ matchKey: string; forecast: EnemyAirStatus | null }>();
const emit = defineEmits<{ done: [] }>();
const snapshot = useSnapshot();
const players = computed(() => {
  const m = snapshot.value?.current;
  return (m?.players ?? []).filter(p => p.team !== "spectators").map(p => {
    const auto: AirSide | null = p.isSelf ? "ally" : m?.rosterKnown && (m.selfTeam === "alpha" || m.selfTeam === "bravo") && p.team
      ? p.team === m.selfTeam ? "ally" : "enemy" : null;
    return { id: p.id, name: p.name || p.logName || String(p.id), self: p.isSelf, auto };
  });
});
const sides = ["ally", "enemy"] as const;
const countries = [null, "us", "ru"] as const;
const field = (s: AirSide) => s === "ally" ? "allyCountry" : "enemyCountry";
const sideName = (s: AirSide) => s === "ally" ? tr("我方") : tr("敌方");
const countryName = (c: AirCountry | null) => c === "us" ? tr("美军") : c === "ru" ? tr("俄军") : tr("未指定");
const draft = ref(copyLineup(props.forecast?.lineup));
const grouped = (s: AirSide | null) => players.value.filter(p => (draft.value.sides[p.id] ?? p.auto) === s);
const chosen = ref<number | null>(null), over = ref<AirSide | null>(null), busy = ref(false), failure = ref("");
function move(id: number | null, side: AirSide) {
  const p = players.value.find(p => p.id === id);
  if (!p || p.self || busy.value) return;
  if (side === p.auto) delete draft.value.sides[p.id]; else draft.value.sides[p.id] = side;
  chosen.value = null;
}
// Pointer capture avoids WebView2's native file drag handler. Tapping a player then a team also works.
let drag: {id:number; x:number; y:number; moved:boolean} | null = null;
let suppressClick = false;
function down(e: PointerEvent, id: number) {
  if (!e.isPrimary || e.button !== 0 || busy.value) return;
  suppressClick = false; drag = { id, x:e.clientX, y:e.clientY, moved:false };
  (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
}
function sideAt(e: PointerEvent) {
  const v = document.elementFromPoint(e.clientX, e.clientY)?.closest<HTMLElement>("[data-drop-side]")?.dataset.dropSide;
  return v === "ally" || v === "enemy" ? v : null;
}
function motion(e: PointerEvent) {
  if (!drag || !e.isPrimary) return;
  if (Math.hypot(e.clientX-drag.x, e.clientY-drag.y)>4) drag.moved = true;
  if (drag.moved) { chosen.value=drag.id; over.value=sideAt(e); }
}
function up(e: PointerEvent) {
  if (drag?.moved) { const s=sideAt(e); if(s) move(drag.id,s); suppressClick=true; }
  drag=null; over.value=null;
}
function tap(id:number) { if(!suppressClick) chosen.value = chosen.value===id ? null : id; suppressClick=false; }
let timer=0;
const targetRevision = ref<number | null>(null);
watch([() => props.forecast?.revision, targetRevision], ([applied, requested]) => {
  if(requested != null && applied != null && applied >= requested) { clearTimeout(timer); busy.value=false; emit("done"); }
});
async function apply() {
  if (busy.value) return;
  busy.value=true; failure.value="";
  const lineup=copyLineup(draft.value);
  for(const key of Object.keys(lineup.sides)) if(!players.value.some(p=>p.id===Number(key) && !p.self)) delete lineup.sides[Number(key)];
  try {
    targetRevision.value=await invoke<number>("set_air_lineup", { matchKey:props.matchKey,lineup });
    timer=window.setTimeout(()=>{busy.value=false; targetRevision.value=null;failure.value=tr("尚未收到预测结果，可重试。");},15000);
  } catch(e) {busy.value=false; failure.value=String(e);}
}
onUnmounted(()=>clearTimeout(timer));
</script>
<template>
  <fieldset class="editor air-action" :disabled="busy" @pointerdown.stop @dblclick.stop>
    <p class="hint">{{ tr("拖动昵称，或先点昵称再点队名。") }}</p>
    <div v-if="grouped(null).length" class="waiting"><small>{{ tr("待分队") }}</small>
      <button v-for="p in grouped(null)" :key="p.id" class="chip" :class="{selected:chosen===p.id}" :title="p.name"
        @pointerdown="down($event,p.id)" @pointermove="motion" @pointerup="up" @pointercancel="drag=null;over=null" @click="tap(p.id)">{{ p.name }}</button>
    </div>
    <div class="teams">
      <section v-for="side in sides" :key="side" :data-drop-side="side" :class="{over:over===side}" @click.self="move(chosen,side)">
        <button class="team" @click="move(chosen,side)">{{ sideName(side) }} <small>{{ grouped(side).length }}</small></button>
        <div class="chips" @click.self="move(chosen,side)">
          <button v-for="p in grouped(side)" :key="p.id" class="chip" :title="p.name" :disabled="p.self" :class="{ selected:chosen===p.id }"
            @pointerdown="down($event,p.id)" @pointermove="motion" @pointerup="up" @pointercancel="drag=null;over=null" @click="tap(p.id)">{{ p.name }}</button>
        </div>
        <div class="countries" role="group" :aria-label="sideName(side)">
          <button v-for="c in countries" :key="c ?? 'auto'" :aria-pressed="draft[field(side)]===c" @click="draft[field(side)]=c">{{ countryName(c) }}</button>
        </div>
      </section>
    </div>
    <p v-if="failure" role="alert">{{ failure }}</p>
    <footer><button @click="draft=autoLineup();chosen=null">{{ tr("还原自动") }}</button>
      <button class="apply" @click="apply">{{ busy ? tr("正在刷新…") : tr("刷新预测") }}</button></footer>
  </fieldset>
</template>
<style scoped>
.editor {min-width:0;padding:5px 0;margin:0;border:0;color:var(--bax-fg);font-size:11px;}
.editor .hint {color:var(--bax-muted);margin:0 0 4px}
.teams {display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:4px}
.teams section {display:flex;flex-direction:column;min-width:0;border:1px solid var(--bax-divider);padding:4px;--team:var(--bax-friend)}
.teams section[data-drop-side=enemy] {--team:var(--bax-foe)}
.teams section.over {border-color:var(--team);background:var(--bax-row-hover)}
.editor button {font:inherit;color:inherit;cursor:pointer;border:0;background:var(--bax-surface-2);padding:2px 4px;border-radius:var(--bax-radius-xs)}
.editor button:focus-visible {outline:1px solid var(--bax-accent)}
.editor .team {text-align:left;color:var(--team);background:none;font-weight:700}
.chips,.waiting {display:flex;flex-wrap:wrap;align-content:flex-start;gap:3px;min-height:22px;margin:3px 0}
.editor .chip {max-width:100%;overflow:hidden;white-space:nowrap;text-overflow:ellipsis;touch-action:none;cursor:grab;user-select:none}
.chip:disabled {color:var(--bax-muted);cursor:default}
.editor .selected,.editor .countries [aria-pressed=true] {background:var(--bax-selected-bg);box-shadow:inset 0 0 0 1px var(--bax-selected-edge)}
.countries {display:flex;flex-wrap:wrap;gap:2px;margin-top:auto;padding-top:3px}.countries button {font-size:10px}
footer {display:flex;justify-content:space-between;margin-top:5px}.editor .apply {color:var(--bax-accent-text);font-weight:700}
</style>
