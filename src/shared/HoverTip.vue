<script setup lang="ts">
import { computed, onBeforeUnmount, ref, shallowRef, useId, watch, type CSSProperties } from "vue";

const props = defineProps<{items: {key:string; title:string; detail:string}[]; footer?: string}>();
const tooltipId = useId();
const key = ref("");
const active = computed(() => props.items.find(item => item.key === key.value));
const position = ref<CSSProperties>({});
const tooltip = ref<HTMLElement>();
const portal = shallowRef<HTMLElement | string>("body");
let anchor: Element | null = null;
let timer: ReturnType<typeof setTimeout> | undefined;

function place() {
  if (!anchor?.isConnected) return close();
  const rect = anchor.getBoundingClientRect();
  const margin = 6;
  const width = Math.min(390, window.innerWidth - 2 * margin);
  const below = window.innerHeight - rect.bottom - 2 * margin;
  const above = rect.top - 2 * margin;
  const useAbove = below < (tooltip.value?.scrollHeight ?? 220) && above > below;
  const maxHeight = `${Math.max(1, useAbove ? above : below)}px`;
  position.value = {
    width: `${width}px`,
    left: `${Math.max(margin, Math.min(rect.left, window.innerWidth - width - margin))}px`,
    ...(useAbove ? { bottom: `${window.innerHeight - rect.top + margin}px` } : { top: `${rect.bottom + margin}px` }),
    maxHeight,
    "--tip-height": maxHeight,
  };
}
function open(event: Event, value: string) {
  clearTimeout(timer);
  anchor = event.currentTarget as Element;
  portal.value = anchor.closest<HTMLDialogElement>("dialog[open]") ?? "body";
  key.value = value;
  place();
}
function close() {
  clearTimeout(timer);
  key.value = "";
  anchor = null;
}
function leave() {
  clearTimeout(timer);
  timer = setTimeout(close, 140);
}
function keepOpen() {
  clearTimeout(timer);
}
watch(() => active.value?.key, (activeKey, _, cleanup) => {
  if (!activeKey) return;
  if (tooltip.value) tooltip.value.scrollTop = 0;
  place();
  window.addEventListener("resize", place);
  window.addEventListener("scroll", place, true);
  cleanup(() => {
    window.removeEventListener("resize", place);
    window.removeEventListener("scroll", place, true);
  });
}, { flush: "post" });
onBeforeUnmount(() => clearTimeout(timer));
function trigger(value: string) {
  return {
    tabindex: 0,
    "aria-describedby": active.value?.key === value ? tooltipId : undefined,
    onMouseenter: (event: MouseEvent) => open(event,value),
    onMouseleave: leave,
    onFocus: (event: FocusEvent) => open(event,value),
    onBlur: close,
    onKeydown(event: KeyboardEvent) {
      if (event.key === "Escape" && active.value) {
        event.preventDefault();
        event.stopPropagation();
        close();
      }
      if (active.value && (event.key === "ArrowDown" || event.key === "ArrowUp")) {
        event.preventDefault();
        tooltip.value?.scrollBy(0,event.key === "ArrowDown" ? 40 : -40);
      }
    },
  };
}
</script>
<template>
  <slot :trigger="trigger" />
  <Teleport :to="portal">
    <div v-if="active" :id="tooltipId" ref="tooltip" role="tooltip" class="label-tip" :style="position"
      @mouseenter="keepOpen" @mouseleave="leave">
      <strong>{{ active.title }}</strong>
      <slot name="graphic" />
      <div class="tip-detail">{{ active.detail }}</div>
      <small v-if="footer" class="tip-footer">{{ footer }}</small>
    </div>
  </Teleport>
</template>
<style scoped>
.label-tip { position:fixed; z-index:1000; box-sizing:border-box; overflow:auto; overscroll-behavior:contain; padding:8px 10px; border:1px solid var(--bax-border); border-radius:var(--bax-radius-sm); background:var(--bax-surface,#18212a); color:var(--bax-fg); text-align:left; font-size:calc(12px * var(--bax-font-scale)); line-height:1.5; }
.label-tip strong { display:block; margin-bottom:3px; }
.tip-detail { white-space:pre-line; overflow-wrap:anywhere; font-variant-numeric:tabular-nums; }
.tip-footer { display:block; margin-top:6px; color:var(--bax-muted, #8b949e); font-size:.9em; text-align:right; }
</style>
