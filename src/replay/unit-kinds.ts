// 单位画成哪种模型、放在空中还是地面。兵种（UnitClass）只看单位表的 CategoryType 与 Role，
// 同一兵种里形态可以差很远：侦察类有徒步小队、侦察坦克、侦察步战和无人机，“其他”类有指挥车、气球和舰船。
// 这里再按单位表的 Type 与 Role 细分。不依赖 three，单元测试直接导入。

import type { UnitClass } from "../shared/bindings/UnitClass";

/** 兵种之外的形态变体：侦察类里的徒步小队、侦察坦克、侦察步战，固定翼与旋翼无人机。 */
export type UnitVariant = "reconFoot" | "reconTank" | "reconIfv" | "drone" | "rotorDrone";

/** 单位表的 Type 字段。 */
export const UnitType = { Foot: 2, Vehicle: 4, Rotary: 8, FixedWing: 16, Ship: 32 } as const;
/** 单位表 Role 里用到的几个值。 */
const Role = { Ifv: 10, Tank: 11, Supply: 14, Uav: 100 } as const;

/**
 * 各类单位的最大合理速度（米每秒），用来区分快速移动和瞬移（下车、进楼、出生点调整）。
 * 取值远高于回放里实测的正常速度：车辆约 20、直升机约 80、固定翼约 200～400 米每秒。
 */
export function maxSpeedOf(type: number) {
  switch (type) {
    case UnitType.Foot: return 30;
    case UnitType.Rotary: return 200;
    case UnitType.FixedWing: return 1000;
    default: return 60;
  }
}

/** 旋翼与固定翼（含无人机、气象气球）在空中：按回放高度放置，不贴地、不进林、不留残骸。 */
export const isAirborneType = (type: number) => type === UnitType.Rotary || type === UnitType.FixedWing;

/**
 * 画哪个模型：先按 Type 分出徒步、旋翼、固定翼，再在车辆里按 Role 细分。role 未知时传 -1。
 * 舰船和其余无法归类的单位用“其他”的标记。
 */
export function modelKindOf(kind: UnitClass, type: number, role: number): UnitClass | UnitVariant {
  switch (type) {
    case UnitType.Foot:
      return kind === "recon" ? "reconFoot" : "infantry";
    case UnitType.Rotary:
      return kind === "helicopter" && role !== Role.Uav ? "helicopter" : "rotorDrone";
    case UnitType.FixedWing:
      // 气象气球也是“其他”类的无人机角色，画成悬空的标记
      if (kind === "other") return "other";
      return kind === "recon" || role === Role.Uav ? "drone" : "jet";
  }
  if (kind === "recon") return role === Role.Tank ? "reconTank" : role === Role.Ifv ? "reconIfv" : "recon";
  // 指挥车、训练靶车：形态按 Role 借用坦克、步战、运输车
  if (kind === "other" && type === UnitType.Vehicle) {
    return role === Role.Tank ? "tank" : role === Role.Ifv ? "ifv" : role === Role.Supply ? "transport" : "other";
  }
  return kind;
}
