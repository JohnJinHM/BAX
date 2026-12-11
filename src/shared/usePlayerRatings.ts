import { computed } from "vue";
import type { StrengthRating } from "./bindings/StrengthRating";
import { commands, useSnapshot } from "./engine";
import { includesMaggot, includesStrength, ratingMode, type DisplayPage } from "./player-display";
import { useMaggotRatings } from "./useMaggotRatings";
import { usePlayerValues } from "./usePlayerValues";

export type PlayerRating = { maggot?: string; strength?: StrengthRating };

export function usePlayerRatings(page: DisplayPage, playerIds: () => number[], careerRevision?: () => unknown) {
  const snapshot = useSnapshot();
  const mode = computed(() => ratingMode(snapshot.value, page));
  const maggot = useMaggotRatings(() => includesMaggot(mode.value) ? playerIds() : []);
  const strength = usePlayerValues(() => includesStrength(mode.value) ? playerIds() : [], commands.strengthRatings,
    () => includesStrength(mode.value) ? careerRevision?.() : undefined);

  return computed<Partial<Record<number, PlayerRating>>>(() => {
    const result: Partial<Record<number, PlayerRating>> = {};
    if (includesStrength(mode.value)) {
      for (const [id, value] of Object.entries(strength.value)) {
        if (value) result[Number(id)] = { strength: value };
      }
    }
    if (includesMaggot(mode.value)) {
      for (const [id, value] of Object.entries(maggot.value)) {
        if (value) (result[Number(id)] ??= {}).maggot = value;
      }
    }
    return result;
  });
}
