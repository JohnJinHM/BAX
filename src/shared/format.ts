import { mapName } from "../i18n";
import { locale, tr } from "../i18n/vue";
import classPalette from "./bindings/UnitClassPalette.json";
import type { ErrorKind } from "./bindings/ErrorKind";
import type { FetchState } from "./bindings/FetchState";
import type { Phase } from "./bindings/Phase";
import type { Team } from "./bindings/Team";
import type { UnitClass } from "./bindings/UnitClass";

export function mapLabel(name: string) {
  void locale.value;
  return mapName(name);
}

/** 毫秒 → m:ss，负数带负号。 */
export function mmss(ms: number): string {
  const total = Math.floor(Math.abs(ms) / 1000);
  const minutes = Math.floor(total / 60);
  const seconds = total % 60;
  return `${ms < 0 ? "-" : ""}${minutes}:${String(seconds).padStart(2, "0")}`;
}

/** 解析 m:ss 或 mm:ss，前面可以带负号；无法解析时返回 null。 */
export function parseMmss(text: string): number | null {
  const match = /^\s*(-)?(\d{1,3}):([0-5]\d)\s*$/.exec(text);
  if (!match) return null;
  const value = (Number(match[2]) * 60 + Number(match[3])) * 1000;
  return match[1] ? -value : value;
}

export const phaseNames: Record<Phase, string> = {
  get waitingRoom() { return tr("等待室"); },
  get loading() { return tr("加载中"); },
  get deployment() { return tr("准备阶段"); },
  get inBattle() { return tr("对局中"); },
  get ended() { return tr("已结束"); },
};

export const teamNames: Record<Team, string> = {
  alpha: "Alpha",
  bravo: "Bravo",
  get spectators() { return tr("观战"); },
};

export const errorNames: Record<ErrorKind, string> = {
  get timeout() { return tr("超时"); },
  get network() { return tr("网络错误"); },
  get rateLimited() { return tr("被限流"); },
  get rejected() { return tr("被拒绝"); },
  get notFound() { return tr("未收录"); },
  get server() { return tr("站点出错"); },
  get decode() { return tr("解析失败"); },
  get config() { return tr("配置错误"); },
};

export function fetchText(state: FetchState): string {
  switch (state.state) {
    case "idle":
      return "";
    case "queued":
      return tr("排队");
    case "fetching":
      return tr("查询中");
    case "failed":
      return errorNames[state.kind];
  }
}

export function rating(value: number | null | undefined): string {
  return value == null ? "–" : String(Math.round(value));
}

export function percent(value: number | null | undefined): string {
  return value == null ? "–" : `${Math.round(value * 100)}%`;
}

export function overlayEncounters(total: number): string {
  if (total <= 0) return "";
  return tr("遇{0}", total > 99 ? "99+" : total);
}

export function ratio(value: number | null | undefined): string {
  return value == null ? "–" : value.toFixed(2);
}

export function minutes(value: number | null | undefined): string {
  return value == null ? "–" : tr("{0} 分钟", Math.round(value));
}

/** 距今多久，粗略到分钟、小时、天。 */
export function ago(at: number | null | undefined, now: number): string {
  if (at == null) return tr("从未");
  const seconds = Math.max(0, Math.round((now - at) / 1000));
  if (seconds < 60) return tr("刚刚");
  if (seconds < 3600) return tr("{0} 分钟前", Math.floor(seconds / 60));
  if (seconds < 86400) return tr("{0} 小时前", Math.floor(seconds / 3600));
  return tr("{0} 天前", Math.floor(seconds / 86400));
}

// Width is normalized to the default font size by the treemap.
const shortClass: Partial<Record<UnitClass, [number, string]>> = {
  ifv: [175, "IFV/TD"], recon: [115, "Recon"], airDefense: [100, "AD"],
  helicopter: [96, "Heli"], jet: [155, "Jets"], artillery: [78, "Arty"],
  transport: [90, "Trans."], infantry: [72, "Inf."],
};
export function unitClassCaption(kind: UnitClass, width: number): string {
  const compact = shortClass[kind];
  if (locale.value === "en" && compact && width < compact[0]) return compact[1];
  if (locale.value === "zh-CN" && kind === "ifv" && width < 120) return width < 64 ? "步战类" : "步战/反坦";
  return unitClassNames[kind];
}

export const unitClassNames: Record<UnitClass, string> = {
  get recon() { return tr("侦察"); },
  get infantry() { return tr("步兵"); },
  get tank() { return tr("坦克"); },
  get ifv() { return tr("步战与反坦克车"); },
  get transport() { return tr("运输车"); },
  get supply() { return tr("补给"); },
  get airDefense() { return tr("防空"); },
  get artillery() { return tr("火炮"); },
  get helicopter() { return tr("直升机"); },
  get jet() { return tr("固定翼"); },
  get other() { return tr("其他"); },
};

/**
 * 兵种构成图与筛选、区间统计共用类别顺序；每类颜色固定，不按各玩家的价值重新排序。
 */
export const compositionGroups = (Object.keys(unitClassNames) as UnitClass[]).map(key => ({
  key, get name() { return unitClassNames[key]; }, classes: [key],
  color: classPalette[key].composition, deploymentColor: classPalette[key].deployment,
}));

/**
 * 出兵时间线（散点）的分组。散点里任意两组都可能相邻，参考色板只有前三个色位能两两区分，
 * 所以只分三组加灰色，并用形状作第二种编码。
 */
export const sortieGroups: { key: string; name: string; color: string; symbol: string; classes: UnitClass[] }[] = [
  { key: "ground", get name() { return tr("地面作战"); }, color: "#3987e5", symbol: "circle", classes: ["tank", "ifv", "infantry", "recon"] },
  { key: "support", get name() { return tr("火炮与防空"); }, color: "#d95926", symbol: "triangle", classes: ["artillery", "airDefense"] },
  { key: "air", get name() { return tr("空中"); }, color: "#199e70", symbol: "diamond", classes: ["helicopter", "jet"] },
  { key: "logistics", get name() { return tr("运输、补给与其他"); }, color: "#8b949e", symbol: "rect", classes: ["transport", "supply", "other"] },
];

/** 整数加千位分隔；缺失为 –。 */
export function count(value: number | null | undefined): string {
  return value == null ? "–" : Math.round(value).toLocaleString(locale.value);
}
