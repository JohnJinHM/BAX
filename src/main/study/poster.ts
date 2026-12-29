import { tr } from "../../i18n/vue";
import { calibratedAxes, combatAxes, preferenceAxes } from "../../shared/player-analysis";
import { radarSeries, type RadarValues } from "../career/performance";
import { metricLabel, ratingLabel } from "./labels";
import type { ShareCard } from "./share";

type Options = { radar?: RadarValues; baselines?: Record<string, number> };
const ink = "#f1f5e9", muted = "#bdc4ba", accent = "#f4d42a", rule = "#454a42";
const columns = [48, 632];
const graphemes = new Intl.Segmenter(undefined, { granularity: "grapheme" });

// 每个文字槽独立测量。先等比缩小字号，仍过长才按完整字素截断，不用 fillText 的横向压缩。
function fit(ctx: CanvasRenderingContext2D, text: string, width: number, size: number, weight: number) {
  const font = (px: number) => {
    ctx.font = weight + " " + px + 'px "Inter Variable", "Segoe UI", "Microsoft YaHei UI", sans-serif';
  };
  font(size);
  const measured = ctx.measureText(text).width;
  if (measured <= width) return text;
  font(Math.max(Math.floor(size * .78), Math.floor(size * width / measured)));
  if (ctx.measureText(text).width <= width) return text;
  let prefix = "";
  for (const { segment } of graphemes.segment(text)) {
    if (ctx.measureText(prefix + segment + "…").width > width) break;
    prefix += segment;
  }
  return prefix + "…";
}

// 先按信息区预留行高，再绘制同一份预览、文件和无障碍说明。
export function drawCard(canvas: HTMLCanvasElement, card: ShareCard, options: Options = {}) {
  const lists = card.lists ?? [];
  const listRows = [];
  for (let i = 0; i < lists.length; i += 2) {
    const pair = lists.slice(i, i + 2);
    listRows.push({ pair, height: 80 + Math.max(...pair.map(s => s.rows.length)) * 42 });
  }
  const player = card.kind === "player", match = card.kind === "match";
  const top = card.nickname ? 152 : 80;
  const radarTop = top + (player ? 184 + (card.trend.length > 1 ? 116 : 0) : 220);
  const extrasTop = radarTop + 384;
  canvas.width = 1200;
  canvas.height = extrasTop + (card.overview ? 240 : 0) + listRows.reduce((h, row) => h + row.height, 0) + 36;
  const ctx = canvas.getContext("2d");
  if (!ctx) throw Error(tr("导出失败"));

  const description: string[] = [];
  ctx.textBaseline = "middle";
  const text = (x: number, y: number, s: string, width: number, size = 21, color = muted,
    weight = 500, align: CanvasTextAlign = "left") => {
    const value = s.replace(/\s+/gu, " ").trim();
    description.push(value);
    ctx.textAlign = align;
    ctx.fillStyle = color;
    ctx.fillText(fit(ctx, value, width, size, weight), x, y);
  };
  const box = (x: number, y: number, w: number, h: number, color: string | CanvasGradient) => {
    ctx.fillStyle = color;
    ctx.beginPath();
    ctx.roundRect(x, y, w, h, 0);
    ctx.fill();
  };
  const line = (x: number, y: number, u: number, v: number, color = rule, w = 2) => {
    ctx.beginPath();
    ctx.moveTo(x, y);
    ctx.lineTo(u, v);
    ctx.lineWidth = w;
    ctx.strokeStyle = color;
    ctx.stroke();
  };
  const divider = (y: number) => line(48, y, 1152, y);
  const fade = (a: string, b: string, start: number, end: number) => {
    const gradient = ctx.createLinearGradient(0, start, 0, end);
    gradient.addColorStop(0, a);
    gradient.addColorStop(1, b);
    return gradient;
  };

  const radar = (x: number, units: boolean) => {
    const y = radarTop + 212, radius = 120;
    const axes = calibratedAxes(units ? preferenceAxes : combatAxes, options.baselines ?? {});
    const data = (options.radar ?? card.radar)?.[units ? "preferences" : "combat"] ?? [];
    const point = (i: number, r: number): [number, number] => {
      const angle = i * 2 * Math.PI / axes.length;
      return [x + r * Math.sin(angle), y - r * Math.cos(angle)];
    };
    const series = radarSeries(axes, data);
    const radii = series.current.map(v => v == null ? null : v * radius);
    text(x - 260, radarTop + 32, units ? tr("单位偏好") : tr("作战效能"), 360, 24, ink, 700);
    if (radii.every(r => r == null)) {
      text(x, y, tr("暂无数据"), 400, 23, muted, 500, "center");
      return;
    }
    for (let ring = 1; ring <= 5; ring++) {
      axes.forEach((_, i) => line(...point(i, ring * 24), ...point(i + 1, ring * 24), "#ffffff30", 1.5));
    }
    axes.forEach((_, i) => line(x, y, ...point(i, radius), "#ffffff30", 1.5));
    ctx.setLineDash([6, 5]);
    series.reference.forEach((v, i) => {
      if (v != null) line(...point(i, v * radius), ...point(i + 1, v * radius), "#bbcee1", 2);
    });
    ctx.setLineDash([]);
    if (radii.every(r => r != null)) {
      ctx.beginPath();
      radii.forEach((r, i) => ctx.lineTo(...point(i, r)));
      ctx.closePath();
      ctx.fillStyle = fade(accent + "58", accent + "12", y - radius, y + radius);
      ctx.fill();
    }
    axes.forEach((axis, i) => {
      const r = radii[i], next = radii[(i + 1) % axes.length], v = data[i];
      if (r != null) {
        if (next != null) line(...point(i, r), ...point(i + 1, next), accent, 3);
        ctx.beginPath();
        ctx.arc(...point(i, r), 4, 0, 2 * Math.PI);
        ctx.fillStyle = accent;
        ctx.fill();
      }
      const value = v == null ? "–" : units ? metricLabel(v, 1) + "%" : metricLabel(v, i === 1 ? 1 : 0);
      if (i === 0 || i === axes.length / 2) {
        const unit = !units && v != null ? " " + axis.unit : "";
        text(x, y + (i ? 148 : -148), axis.label + "  " + value + unit, 420, 21, ink, 650, "center");
      } else {
        const [u, b] = point(i, 142);
        const align = u < x ? "right" : "left";
        const width = 260 - Math.abs(u - x);
        text(u, b - 12, axis.label, width, 19, muted, 550, align);
        const unit = axis.key === "efficiency" && v != null ? " " + axis.unit : "";
        text(u, b + 14, value + unit, width, 22, ink, 700, align);
      }
    });
  };

  const elo = (x: number, y: number) => {
    const { before, after, delta, trend } = card;
    if (match && before == null && after == null && delta == null) {
      text(x, y + 68, tr("本场没有 ELO 变化数据"), 626, 24);
      return;
    }
    const change = delta === 0 ? "±0" : ratingLabel(delta, true);
    const color = delta == null || delta === 0 ? muted : delta < 0 ? "#ff927a" : "#a3de8d";
    text(x, y + 29, match ? tr("本场 ELO 变化") : tr("ELO 走势"), 400, 21, muted, 600);
    text(1152, y + 29, change, 172, 27, color, 700, "right");
    if (!match && trend.length < 2) {
      text(x, y + 80, trend.length ? ratingLabel(after) : tr("暂无数据"), 580, 32, ink);
      return;
    }
    text(x, y + 80, ratingLabel(before), 136, 38, ink, 650);
    text(1152, y + 80, ratingLabel(after), 136, 38, accent, 700, "right");
    const left = x + 152, right = 1000;
    if (match) {
      line(left, y + 80, right, y + 80, muted, 2);
      for (const offset of [-9, 9]) line(right - 11, y + 80 + offset, right, y + 80, muted, 2);
    } else {
      const min = Math.min(...trend), range = Math.max(...trend) - min;
      for (const offset of [52, 80, 108]) line(left, y + offset, right, y + offset, rule, 1);
      ctx.beginPath();
      trend.forEach((v, i) => ctx.lineTo(left + i * (right - left) / (trend.length - 1),
        y + 108 - (range ? (v - min) / range : .5) * 56));
      ctx.strokeStyle = accent;
      ctx.lineWidth = 3;
      ctx.stroke();
      ctx.lineTo(right, y + 109);
      ctx.lineTo(left, y + 109);
      ctx.fillStyle = fade(accent + "55", accent + "00", y + 52, y + 109);
      ctx.fill();
    }
  };

  const overview = (y: number, metrics: ShareCard["metrics"]) => {
    metrics.forEach(({ label, value }, i) => {
      const x = 48 + i % 4 * 280, row = y + Math.floor(i / 4) * 90;
      text(x, row + 24, label, 256);
      text(x, row + 63, value, 256, 37, i === 0 ? accent : ink, 700);
    });
  };

  box(0, 0, 1200, canvas.height, fade("#272a24", "#151714", 0, 700));
  box(0, 0, 1200, 7, accent);
  for (const x of [57, 70]) line(x, 30, x - 8, 56, accent, 7);
  text(85, 46, "BAX", 92, 36, ink, 900);
  text(200, 46, card.heading, 270, 25, ink, 700);
  const scope = card.kind === "player" ? card.period : [card.period, card.title, card.detail].join("   /   ");
  text(1152, 46, scope, 660, 22, muted, 550, "right");
  if (card.nickname) text(48, 109, card.nickname, 1104, 44, ink, 700);
  divider(top);
  if (card.kind === "player") {
    overview(top, card.metrics);
    if (card.trend.length > 1) {
      divider(top + 184);
      elo(48, top + 184);
    }
  } else {
    text(48, top + 28, match ? tr("本场结果") : tr("排位胜率"), 208);
    text(48, top + 71, card.result, 210, 46, ink, 750);
    text(292, top + 28, "K/D", 152);
    text(292, top + 71, card.kd, 160, 46, ink, 750);
    text(48, top + 110, card.record, 410, 19);
    line(478, top + 18, 478, top + 112);
    elo(510, top);
    box(0, top + 134, 1200, 86, "#ffffff09");
    text(48, top + 177, match ? tr("本场数据") : tr("场均数据"), 124, 20, accent, 650);
    card.metrics.forEach(({ label, value }, i) => {
      const x = 256 + i * 163;
      text(x, top + 158, label, 153, 19, muted, 500, "center");
      text(x, top + 194, value, 153, 29, ink, 650, "center");
    });
  }
  divider(radarTop);
  line(600, radarTop + 24, 600, radarTop + 364);
  radar(308, false);
  radar(892, true);

  let y = extrasTop;
  if (card.overview) {
    divider(y);
    text(48, y + 32, tr("排位总览"), 1104, 24, accent, 700);
    overview(y + 48, card.overview);
    y += 240;
  }
  for (const { pair, height } of listRows) {
    divider(y);
    pair.forEach((list, i) => {
      const left = columns[i], right = pair.length === 1 ? 1152 : left + 520;
      text(left, y + 35, list.title, 292, 24, accent, 700);
      text(right, y + 35, list.hint, 212, 18, muted, 500, "right");
      list.rows.forEach(({ label, value }, index) => {
        const row = y + 80 + index * 42;
        if (index) line(left, row - 21, right, row - 21, rule, 1);
        const column = list.key === "recent" ? 184 : 148;
        text(left, row, label, right - left - column - 12, 22, ink, 550);
        text(right, row, value, column, 21, muted, 650, "right");
      });
    });
    y += height;
  }
  if (card.winRate != null) {
    box(48, y + 12, 1104, 5, rule);
    if (card.winRate > 0) box(48, y + 12, 1104 * card.winRate, 5, accent);
  }
  return description.join(" · ");
}
