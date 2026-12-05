import { t } from "../i18n";
import { clock } from "./playback";
import type { ReplayScene } from "./scene";
import type { PlayerStyle } from "./theme";

/** Every bar uses the full height of its lane as a hit target. The range slider has its own lane below. */
export function addDeathBars(pins: HTMLElement, scene: ReplayScene, styles: Map<number, PlayerStyle>, seek: (at: number) => void) {
  const duration = Math.max(1, scene.duration);
  const count = Math.max(1, Math.min(100, Math.ceil(duration / 10), Math.floor(pins.clientWidth / 12)));
  const bins = Array.from({ length: count }, (): ReplayScene["deaths"] => []);
  for (const event of scene.deaths) {
    const at = event[0];
    if (at >= 0 && at <= duration) bins[Math.min(count - 1, Math.floor(at / duration * count))].push(event);
  }
  const peak = Math.max(1, ...bins.map(events => events.length));
  const popover = document.createElement("div");
  popover.className = "rv-death-popover";
  popover.setAttribute("role", "group");
  const bars: HTMLButtonElement[] = [];
  let active: HTMLButtonElement | null = null;
  function close() {
    active?.setAttribute("aria-expanded", "false");
    active = null;
    popover.remove();
  }
  const name = (id: number) => {
    const unit = scene.byId.get(id);
    const label = document.createElement("span");
    label.textContent = unit?.name || (id ? t("单位 #{0}", id) : t("击毁者未知"));
    label.title = unit ? `${unit.name} · #${id}` : label.textContent;
    const color = unit && styles.get(unit.player)?.color;
    if (color) label.style.color = color;
    return label;
  };

  bins.forEach((events, i) => {
    if (!events.length) return;
    const bin = document.createElement("div");
    bin.className = "rv-death-bin";
    bin.style.left = `${i / count * 100}%`;
    bin.style.width = `${100 / count}%`;
    const bar = document.createElement("button");
    bar.type = "button";
    bar.className = "rv-death";
    bar.style.setProperty("--bar-height", `${Math.max(9, events.length / peak * 100)}%`);
    const summary = t("{0}–{1} · {2} 次摧毁", clock(i * duration / count), clock((i + 1) * duration / count), events.length);
    bar.setAttribute("aria-label", summary + t("，跳至首个事件"));
    bar.setAttribute("aria-expanded", "false");
    bar.tabIndex = bars.length ? -1 : 0;
    bars.push(bar);
    bin.append(bar);
    pins.append(bin);

    function open() {
      if (active === bar) return;
      close();
      active = bar;
      bar.setAttribute("aria-expanded", "true");
      const heading = document.createElement("strong");
      heading.textContent = summary;
      popover.setAttribute("aria-label", summary);
      const list = document.createElement("div");
      list.className = "rv-death-list";
      for (const [at, killer, victim] of events) {
        const row = document.createElement("button");
        row.type = "button";
        const time = document.createElement("time");
        time.textContent = clock(at);
        const arrow = document.createElement("span");
        arrow.textContent = "›";
        arrow.setAttribute("aria-label", t("击毁"));
        row.append(time, name(killer), arrow, name(victim));
        row.onclick = () => seek(at);
        list.append(row);
      }
      popover.replaceChildren(heading, list);
      bin.append(popover);
      const bounds = pins.closest(".rv")!.getBoundingClientRect();
      const anchor = bin.getBoundingClientRect();
      const left = Math.min(bounds.right - popover.offsetWidth - 6,
        Math.max(bounds.left + 6, anchor.left + (anchor.width - popover.offsetWidth) / 2));
      popover.style.left = `${left - anchor.left}px`;
    }

    bin.onpointerenter = open;
    bin.onpointerleave = () => { if (active === bar && !popover.contains(document.activeElement)) close(); };
    bin.addEventListener("focusout", e => {
      if (active === bar && !bin.contains(e.relatedTarget as Node | null)) close();
    });
    bar.onfocus = () => {
      for (const other of bars) other.tabIndex = other === bar ? 0 : -1;
      open();
    };
    bar.onclick = () => { open(); seek(events[0][0]); };
    bin.onkeydown = e => {
      if (e.key === "Escape") {
        bar.focus();
        close();
      } else if (e.target === bar && (e.key === "ArrowLeft" || e.key === "ArrowRight")) {
        const index = bars.indexOf(bar) + (e.key === "ArrowLeft" ? -1 : 1);
        bars[Math.max(0, Math.min(bars.length - 1, index))].focus();
      } else if (e.target === bar && e.key === "ArrowDown") {
        open();
        popover.querySelector("button")?.focus();
      } else return;
      e.preventDefault();
      e.stopPropagation();
    };
  });
}
