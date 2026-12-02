<script lang="ts">
// Only one popup can own the overlay window's temporary space.
let dismissCurrent: (() => void) | undefined;
</script>

<script setup lang="ts">
import { computed, inject, onBeforeUnmount, ref, shallowRef, useId, watch } from "vue";
import { overlayTooltipKey } from "./overlay-tooltip";

const props = defineProps<{items: {key:string; title:string; detail:string}[]; footer?: string}>();
const host = inject(overlayTooltipKey, null);
const tooltipId = useId();
const key = ref("");
const active = computed(() => props.items.find(item => item.key === key.value));
const tooltip = ref<HTMLElement>();
const detail = ref<HTMLElement>();
const nav = ref<HTMLElement>();
const page = ref(0);
const pages = ref(1);
const portal = shallowRef<HTMLElement | string>("body");
let anchor: Element | null = null;
let timer: ReturnType<typeof setTimeout> | undefined;
let frame = 0;

function place() {
  const el = tooltip.value, body = detail.value;
  if (!anchor?.isConnected || anchor.closest("[inert]") || !anchor.getClientRects().length) return close();
  if (!el || !body || !nav.value) return;
  const rect = anchor.getBoundingClientRect();
  const area = host?.bounds();
  const margin = 6;
  const width = area?.width ?? window.innerWidth;
  const height = area?.height ?? window.innerHeight;
  const screenOffset = area ? area.screenTop - area.panelTop : 0;
  const top = rect.top + screenOffset, bottom = rect.bottom + screenOffset;
  const limit = Math.max(1, height - 2 * margin);

  const graphic = el.querySelector("svg");
  const preferredWidth = graphic ? 350 : (active.value?.detail.length ?? 0) > 320 ? 540 : 390;
  el.style.maxWidth = `${Math.max(1, Math.min(width - 2 * margin, preferredWidth))}px`;
  el.style.width = graphic ? "350px" : "max-content";
  el.style.setProperty("--tip-room", `${limit}px`);
  body.style.height = "";
  nav.value.hidden = true;
  const natural = el.offsetHeight;
  if (natural > limit) {
    // Flow the remaining text into adjacent pages when it exceeds a whole screen.
    el.style.width = `${el.offsetWidth}px`;
    nav.value.hidden = false;
    const available = Math.max(1, limit - (el.offsetHeight - body.offsetHeight));
    body.style.height = `${available}px`;
    pages.value = Math.max(1, Math.ceil(body.scrollWidth / Math.max(1, body.clientWidth)));
  } else {
    pages.value = 1;
  }
  page.value = Math.min(page.value, pages.value - 1);
  const h = el.offsetHeight;
  const below = height - bottom - margin * 2;
  const above = top - margin * 2;
  let y = below >= h || below >= above ? bottom + margin : top - h - margin;
  y = Math.max(margin, Math.min(y, height - h - margin));
  const originX = area?.panelLeft ?? 0;
  let x = Math.max(originX + margin, Math.min(rect.left, originX + width - el.offsetWidth - margin));
  if (!area && y < bottom && y + h > top) {
    if (rect.right + el.offsetWidth + margin * 2 <= width) x = rect.right + margin;
    else if (rect.left >= el.offsetWidth + margin * 2) x = rect.left - el.offsetWidth - margin;
  }
  if (host && area) {
    const localY = y - area.screenTop;
    const inset = Math.ceil(Math.max(0, -localY + margin));
    host.fit(inset, Math.ceil(Math.max(0, localY + h + margin - area.panelHeight)));
    y = area.originTop + localY + inset;
  }
  el.style.left = `${x}px`;
  el.style.top = `${y}px`;
}
function schedule() {
  cancelAnimationFrame(frame);
  frame = requestAnimationFrame(place);
}
function open(event: Event, value: string) {
  if (dismissCurrent && dismissCurrent !== close) dismissCurrent();
  dismissCurrent = close;
  clearTimeout(timer);
  anchor = event.currentTarget as Element;
  portal.value = anchor.closest<HTMLDialogElement>("dialog[open]") ?? "body";
  if (key.value !== value) page.value = 0;
  key.value = value;
  schedule();
}
function close() {
  clearTimeout(timer);
  cancelAnimationFrame(frame);
  if (dismissCurrent === close) {
    dismissCurrent = undefined;
    host?.release();
  }
  key.value = "";
  anchor = null;
}
function leave() {
  clearTimeout(timer);
  timer = setTimeout(close, 180);
}
function keepOpen() { clearTimeout(timer); }
function keydown(event: KeyboardEvent) {
  if (!active.value) return;
  if (event.key === "Escape") {
    event.preventDefault();
    event.stopPropagation();
    close();
  } else if (pages.value > 1 && ["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown"].includes(event.key)) {
    event.preventDefault();
    page.value = Math.max(0, Math.min(pages.value - 1, page.value + (["ArrowLeft", "ArrowUp"].includes(event.key) ? -1 : 1)));
  }
}
watch(active, (item, _, cleanup) => {
  if (!item) { close(); return; }
  place();
  const observer = new ResizeObserver(schedule);
  if (tooltip.value) observer.observe(tooltip.value);
  if (anchor) observer.observe(anchor);
  window.addEventListener("resize", schedule);
  window.addEventListener("scroll", schedule, true);
  cleanup(() => {
    observer.disconnect();
    window.removeEventListener("resize", schedule);
    window.removeEventListener("scroll", schedule, true);
  });
}, { flush: "post" });
onBeforeUnmount(close);
function trigger(value: string) {
  return {
    tabindex: 0,
    "aria-describedby": active.value?.key === value ? tooltipId : undefined,
    onMouseenter: (event: MouseEvent) => open(event,value),
    onMouseleave: leave,
    onFocus: (event: FocusEvent) => open(event,value),
    onBlur: leave,
    onKeydown: keydown,
  };
}
</script>
<template>
  <slot :trigger="trigger" />
  <Teleport :to="portal">
    <div v-if="active" :id="tooltipId" ref="tooltip" role="tooltip" class="label-tip"
      @mouseenter="keepOpen" @mouseleave="leave" @focusin="keepOpen" @focusout="leave" @keydown="keydown">
      <strong>{{ active.title }}</strong>
      <slot name="graphic" />
      <div class="tip-pages"><div ref="detail" class="tip-detail" :style="{ transform: `translateX(-${page * 100}%)` }">{{ active.detail }}</div></div>
      <small v-if="footer" class="tip-footer">{{ footer }}</small>
      <div ref="nav" hidden class="tip-nav">
        <button aria-label="上一页" :disabled="page === 0" @click="page--">‹</button>
        <span aria-live="polite">{{ page + 1 }} / {{ pages }}</span>
        <button aria-label="下一页" :disabled="page + 1 >= pages" @click="page++">›</button>
      </div>
    </div>
  </Teleport>
</template>
<style scoped>
.label-tip { position:fixed; z-index:1000; box-sizing:border-box; padding:8px 10px; border:1px solid var(--bax-border); border-radius:var(--bax-radius-sm); background:var(--bax-surface,#18212a); color:var(--bax-fg); text-align:left; font-size:calc(12px * var(--bax-font-scale)); line-height:1.5; }
.label-tip strong { display:block; margin-bottom:3px; }
.tip-pages { overflow:clip; }
.tip-detail { white-space:pre-line; overflow-wrap:anywhere; font-variant-numeric:tabular-nums; column-count:1; column-gap:0; column-fill:auto; }
.tip-footer { display:block; margin-top:6px; color:var(--bax-muted, #8b949e); font-size:.9em; text-align:right; }
.tip-nav:not([hidden]) { display:flex; justify-content:flex-end; align-items:center; gap:8px; margin-top:5px; }
.tip-nav button { font:inherit; color:inherit; background:transparent; border:1px solid var(--bax-border); border-radius:3px; cursor:pointer; }
.tip-nav button:disabled { opacity:.35; }
</style>
