// 空军计时：己方卡组里的战机卡 + 敌方分阶段历史预测，状态全部由外壳维护（ADR-0004）。
// 对应 src-tauri/src/air.rs 的 AirStatus。

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { shallowRef, type ShallowRef } from "vue";

import type { RosterLineup } from "./roster-lineup";
import type { AirDelays, AirReason } from "./air-timers";

const AIR_EVENT = "bax://air";

export interface AirTimerView {
  reason: AirReason;
  /** 返场时损失的血量百分比 */
  lostHp: number;
  startedAt: number;
  readyAt: number;
  /** 是否已经过左侧“战机”页签饼图/可用状态校准 */
  calibrated: boolean;
}

export interface AirCard extends AirDelays {
  key: string;
  unitId: number;
  name: string;
  country: string;
  cost: number;
  nuke: boolean;
  options: string[];
  copies: number;
  airborne: number;
  timers: AirTimerView[];
}

export interface AirCandidate {
  unitId: number; name: string; image: string; role: number; cost: number | null;
  percent: number; games: number; players: number; weapons: string[]; kitGames: number; otherLongRange: [number, number][];
}
export interface EnemyAirStatus {
  lineup: RosterLineup; revision: number;
  matchKey: string; opening: AirCandidate[]; later: AirCandidate[]; openingHelicopters: AirCandidate[];
  openingCount: [number, number] | null; openingHelicopterCount: [number, number] | null; nukes: [number, number] | null;
  covered: number; opponents: number; playerGames: number; backgroundGames: number;
}

export interface AirStatus {
  gameVersion: string;
  deck: string | null;
  own: AirCard[];
  namesKnown: boolean;
  enemy: EnemyAirStatus;
}

const air = shallowRef<AirStatus | null>(null);
let subscribed = false;

export function useAir(): ShallowRef<AirStatus | null> {
  if (!subscribed) {
    subscribed = true;
    void listen<AirStatus>(AIR_EVENT, (event) => {
      air.value = event.payload;
    });
    invoke<AirStatus | null>("get_air_status").then((status) => {
      air.value ??= status;
    }).catch(() => {});
  }
  return air;
}
