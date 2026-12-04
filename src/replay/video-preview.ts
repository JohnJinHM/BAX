import { clock } from "./playback";
import type { ClipRange, VideoSize } from "./video-export";

export const VIDEO_FPS = 30;

export interface VideoCapture {
  draw(ctx: CanvasRenderingContext2D, time: number, captions: boolean, animationTime: number): void;
  end(): void;
}

/** 在视频的逻辑视口内绘制与回放界面相同的底板、色条和报幕。 */
export function drawKillCaption(ctx: CanvasRenderingContext2D, text: string, style: CSSStyleDeclaration, w: number, h: number) {
  const accent = parseFloat(style.borderLeftWidth);
  const padX = parseFloat(style.paddingLeft), padY = parseFloat(style.paddingTop);
  const line = parseFloat(style.lineHeight) || parseFloat(style.fontSize) * 1.4;
  const maxWidth = w - 32 - 2 * padX - accent;
  if (maxWidth <= 0) return;
  ctx.font = `${style.fontWeight} ${style.fontSize} ${style.fontFamily}`;
  if (ctx.measureText(text).width > maxWidth) {
    const chars = Array.from(text);
    let low = 0, high = chars.length;
    while (low < high) {
      const mid = Math.ceil((low + high) / 2);
      if (ctx.measureText(chars.slice(0, mid).join("") + "…").width <= maxWidth) low = mid;
      else high = mid - 1;
    }
    text = chars.slice(0, low).join("") + "…";
  }
  const width = Math.ceil(ctx.measureText(text).width) + 2 * padX + accent;
  const height = line + 2 * padY, left = (w - width) / 2, top = h - 16 - height;
  ctx.shadowBlur = 0;
  ctx.fillStyle = style.backgroundColor;
  ctx.fillRect(left, top, width, height);
  ctx.fillStyle = style.borderLeftColor;
  ctx.fillRect(left, top, accent, height);
  ctx.fillStyle = style.color;
  ctx.textAlign = "left";
  ctx.textBaseline = "middle";
  ctx.fillText(text, left + accent + padX, top + height / 2);
}

/** 预览与编码共用同一绘帧入口。暂停后立刻归还场景画布，保留最后一帧供比较。 */
export function mountVideoPreview(host: HTMLFieldSetElement, capture: (size: VideoSize) => VideoCapture) {
  const canvas = host.querySelector("canvas")!;
  const ctx = canvas.getContext("2d", { alpha: false })!;
  const play = host.querySelector("button")!;
  const seek = host.querySelector("input")!;
  const time = host.querySelector("time")!;
  let clip: ClipRange | null = null;
  let session: VideoCapture | null = null;
  let pending = 0, position = 0;

  function pause() {
    cancelAnimationFrame(pending);
    pending = 0;
    session?.end();
    session = null;
    play.textContent = "▶";
    play.setAttribute("aria-label", "播放预览");
  }
  function draw() {
    if (!clip || !ctx) return;
    const frame = Math.min(Math.floor((position - clip.start) * VIDEO_FPS / clip.speed),
      Math.ceil((clip.end - clip.start) * VIDEO_FPS / clip.speed - 1e-8) - 1);
    const sample = clip.start + Math.max(0, frame) * clip.speed / VIDEO_FPS;
    const current = session ?? capture(canvas);
    try { current.draw(ctx, sample, clip.captions, frame / VIDEO_FPS); }
    finally { if (!session) current.end(); }
    seek.value = String(position);
    time.textContent = clock(sample);
  }
  play.onclick = () => {
    if (session || !clip) { pause(); return; }
    if (position >= clip.end) position = clip.start;
    session = capture(canvas);
    play.textContent = "Ⅱ";
    play.setAttribute("aria-label", "暂停预览");
    const startTime = performance.now(), from = position;
    const animate = (now: number) => {
      if (!clip) return;
      position = Math.min(clip.end, from + (now - startTime) / 1000 * clip.speed);
      draw();
      if (position < clip.end) pending = requestAnimationFrame(animate);
      else pause();
    };
    pending = requestAnimationFrame(animate);
  };
  seek.oninput = () => { pause(); position = seek.valueAsNumber; draw(); };

  function update(next: ClipRange | null) {
    // 勾选报幕时保留当前帧和预览播放状态。
    if (clip && next && clip.start === next.start && clip.end === next.end && clip.speed === next.speed && clip.size === next.size) {
      clip = next;
      draw();
      return;
    }
    pause();
    if (next && clip?.start !== next.start) position = next.start;
    clip = next;
    host.hidden = !next || !ctx;
    if (!next || !ctx) return;
    position = Math.min(next.end, Math.max(next.start, position));
    seek.min = String(next.start);
    seek.max = String(next.end);
    const k = Math.min(1, 960 / next.size.width, 540 / next.size.height);
    canvas.width = Math.max(1, Math.round(next.size.width * k));
    canvas.height = Math.max(1, Math.round(next.size.height * k));
    draw();
  }
  return { update, pause };
}
