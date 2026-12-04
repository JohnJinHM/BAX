import type { Snapshot } from "./bindings/Snapshot";

export const displayPages = {
  match: "当前对局", overlay: "悬浮窗", history: "比赛记录", sidebar: "玩家边栏", profile: "玩家档案",
} as const;

export type DisplayPage = keyof typeof displayPages;
export const ratingModes = { off: "关闭", maggot: "蛆指数", strength: "实力评级" } as const;
export type RatingMode = keyof typeof ratingModes;

export function ratingMode(snapshot: Snapshot | null, page: DisplayPage): RatingMode {
  const mode = snapshot?.ui[displayKey(page, "ratingMode")];
  return mode === "maggot" || mode === "strength" ? mode : "off";
}

export const badgeNames: Record<string, string> = {
  作: "作者", 挂: "出兵或冷却超限", 疑: "疑似出兵分异常", 标: "社区标记", 远: "远程火力异常", 效: "单位击杀效率",
  小: "疑似小号", 空: "固定翼补给占比", 车: "疑似组排",
};

export function displayKey(page: DisplayPage, feature: string) {
  return `ui.playerDisplay.${page}.${feature}`;
}

export function shown(snapshot: Snapshot | null, page: DisplayPage, feature: string) {
  return snapshot?.ui[displayKey(page, feature)] !== false;
}
