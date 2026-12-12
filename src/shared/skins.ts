import { tr } from "../i18n/vue";
// 内置皮肤目录（ADR-0014）。经典皮肤就是 theme.css 本身，其余每个皮肤对应 src/shared/skins/<id>.css
// 里的一组变量。这个文件不引用其他模块，tests/skins.test.mjs 直接读取它。

export interface SkinInfo {
  id: string;
  name: string;
  description: string;
}

export const skins = [
  { id: "broken-arrow", get name() { return tr("断箭"); }, get description() { return tr("炭灰底色、黄色强调与直角细线面板，参照游戏 HUD。"); } },
  { id: "default", get name() { return tr("经典"); }, get description() { return tr("深蓝灰底色、蓝色强调与圆角面板。"); } },
  { id: "thermal", get name() { return tr("热成像"); }, get description() { return tr("冷紫黑底色、橙色热源强调，本方冷蓝、对方热红，取自热成像的铁虹色板。"); } },
  { id: "orbital", get name() { return tr("轨道"); }, get description() { return tr("冷白页面、石墨侧板与国际橙强调，参照七十年代的航天设备手册。"); } },
  { id: "briefing", get name() { return tr("任务简报"); }, get description() { return tr("深蓝制图台、冰蓝网格与暖橙标记，页首展示地球弧线。"); } },
  { id: "signal-frame", get name() { return tr("信号框"); }, get description() { return tr("湖区实景与石墨磨砂面板，黄色细框标记当前玩家，薄荷绿提示主要操作。"); } },
] as const satisfies readonly SkinInfo[];

export type SkinId = (typeof skins)[number]["id"];

export const defaultSkin: SkinId = "broken-arrow";

/** 设置里存的值不认识（比如皮肤被移除）时退回默认皮肤。 */
export function normalizeSkin(value: unknown): SkinId {
  return skins.some((s) => s.id === value) ? (value as SkinId) : defaultSkin;
}
