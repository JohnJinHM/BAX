// 战况条上的文字。只做文字拼接，不碰界面，便于单独测试。

import type { BattleAlert, BattleSide, BattleStatus } from "./battle";

export const alertText: Record<BattleAlert, string> = {
  getKills: "尽可能获得击杀",
  limitLosses: "控制战损",
  rushZone: "迅速踩点",
  holdZone: "守住点位",
};

const phaseNumerals = ["I", "II", "III"];

export function phaseLabel(phase: number): string {
  return `阶段 ${phaseNumerals[phase - 1] ?? phase}`;
}

export function clock(secs: number): string {
  const whole = Math.max(0, Math.round(secs));
  return `${Math.floor(whole / 60)}:${String(whole % 60).padStart(2, "0")}`;
}

/** 占点星数的下一次变化，例如“1:20 后 +1”；本阶段内不变时为空。 */
export function conquestNote(side: BattleSide): string {
  const change = side.conquestChange;
  if (!change) return "";
  const delta = change.stars - side.conquestStars;
  return `${clock(change.secs)} 后 ${delta > 0 ? "+" : "−"}${Math.abs(delta)}`;
}

/** 击杀差离得失一颗星还有多远，例如“差 150 得星 · 余 100”。 */
export function killNote(status: BattleStatus): string {
  const parts: string[] = [];
  if (status.killNeed != null) parts.push(`差 ${status.killNeed} ${status.killLead < 0 && status.enemy.killStars > 0 ? "破星" : "得星"}`);
  if (status.killSpare != null) parts.push(`余 ${status.killSpare}`);
  return parts.join(" · ");
}
