import { isMessage } from "./index";
import { locale, tr } from "./vue";
import type { FightSyncSummary } from "../shared/bindings/FightSyncSummary";
import type { ImportSummary } from "../shared/bindings/ImportSummary";

// Only localize BAX-authored messages and prefixes. Preserve paths and OS details.
export function nativeText(text: string): string {
  if (locale.value !== "en") return text;
  if (isMessage(text)) return tr(text);
  const cached = /^BAX ([^ ]+) 已缓存。(.+)$/s.exec(text);
  if (cached) return tr("BAX {0} 已缓存。{1}", cached[1], nativeText(cached[2]));
  const schema = /^数据库的结构版本是 (\d+)，这个版本的 BAX 只认识到 (\d+)$/.exec(text);
  if (schema) return tr("数据库的结构版本是 {0}，这个版本的 BAX 只认识到 {1}", schema[1], schema[2]);
  const http = /^(请求被站点拒绝|站点出错)（HTTP (\d+)）$/.exec(text);
  if (http) return tr(http[1] === "站点出错" ? "站点出错（HTTP {0}）" : "请求被站点拒绝（HTTP {0}）", http[2]);
  const network = /^(无法连接数据源|与数据源的连接已中断)（(.+)）$/s.exec(text);
  if (network) return nativeText(network[1]) + tr("（{0}）", network[2]);
  const diag = /^无法写入诊断日志目录 (.+)：(.+)$/s.exec(text);
  if (diag) return tr("无法写入诊断日志目录 {0}：{1}", diag[1], diag[2]);
  const access = /^无法访问 (.+)：(.+)$/s.exec(text);
  if (access) return tr("无法访问 {0}：{1}", access[1], access[2]);
  const parts = /^([^：:]+)(?:：|: )(.+)$/s.exec(text);
  if (parts && isMessage(parts[1])) return tr("{0}：{1}", tr(parts[1]), nativeText(parts[2]));
  return text;
}

export function syncText(result: FightSyncSummary): string {
  const state = result.stopped ? tr("已停止") : tr("查询完成");
  let text = tr("{0} · 已有 {1} 场 · 本次收录 {2} 场", state, result.reused, result.saved);
  if (result.skipped) text += tr(" · 未处理或未收录 {0} 场", result.skipped);
  if (result.failure) text += tr("（{0}）", nativeText(result.failure));
  return text;
}

export function logImportText({ files, matches, failed }: ImportSummary): string {
  return tr("读了 {0} 份日志", files) + tr("，记录 {0} 场比赛", matches) + (failed ? tr("，{0} 项失败", failed) : "");
}

export interface HotkeyError {
  action: "toggleOverlay" | "toggleLock";
  shortcut: string;
  reason: { kind: "reserved" | "duplicate" } | { kind: "invalid" | "unavailable"; detail: string };
}

export function hotkeyText({ action, shortcut, reason }: HotkeyError) {
  const name = action === "toggleOverlay" ? tr("显示 / 隐藏悬浮窗") : tr("锁定 / 解锁悬浮窗");
  switch (reason.kind) {
    case "invalid": return tr("{0}：无法识别“{1}”（{2}）", name, shortcut, reason.detail);
    case "reserved": return tr("{0}：“{1}”已为键盘输入或输入法保留，请换用其他组合", name, shortcut);
    case "duplicate": return tr("{0}：“{1}”与另一个快捷键重复", name, shortcut);
    case "unavailable": return tr("{0}：“{1}”注册失败，可能已被其他程序占用（{2}）", name, shortcut, reason.detail);
  }
}
