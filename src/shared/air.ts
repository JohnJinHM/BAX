// 空军计时：己方卡组里的战机卡与冷却，状态全部由外壳维护（ADR-0004）。
// 对应 src-tauri/src/air.rs 的 AirStatus。

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { shallowRef, watch, type Ref, type ShallowRef } from "vue";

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

export interface AirStatus {
  gameVersion: string;
  deck: string | null;
  own: AirCard[];
  namesKnown: boolean;
}

/** 标准构建和未启用己方冷却时均不读取卡组状态，也不订阅事件。 */
export function useAir(enabled: Readonly<Ref<boolean>>): ShallowRef<AirStatus | null> {
  const air = shallowRef<AirStatus | null>(null);
  watch(enabled, (on, _, onCleanup) => {
    if (!on) { air.value = null; return; }
    let active = true;
    const subscription = listen<AirStatus>(AIR_EVENT, event => {
      if (active) air.value = event.payload;
    });
    void subscription.then(async () => {
      if (!active) return;
      const status = await invoke<AirStatus | null>("get_air_status");
      if (active) air.value ??= status;
    }).catch(() => {});
    onCleanup(() => {
      active = false;
      void subscription.then(stop => stop()).catch(() => {});
    });
  }, { immediate: true });
  return air;
}
