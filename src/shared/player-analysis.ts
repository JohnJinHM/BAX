import type { PlayerFight } from "./bindings/PlayerFight";
import type { OpeningUnit } from "./bindings/OpeningUnit";
import type { UnitClass } from "./bindings/UnitClass";
import type { UnitPreference } from "./bindings/UnitPreference";

// base is the outer radius. Preference axes have an independently measured median.
export interface RadarAxis { key:string; label:string; base:number; low:number; median?:number; unit:string }
export const combatAxes: RadarAxis[] = [
  {key:"kills", label:"击毁", low:10, base:50, unit:"单位"},
  {key:"objectives", label:"占领", low:1, base:3, unit:"次"},
  {key:"survival", label:"存活", low:30, base:70, unit:"%"},
  {key:"efficiency", label:"效率", low:200, base:340, unit:"分/分钟"},
];
export const preferenceAxes: (RadarAxis & {key:UnitClass; symbol:string; median:number})[] = [
  {key:"recon", label:"侦察", symbol:"侦", low:4.781706406404668, median:12.195121951219512, base:22.86665379991257, unit:"%"},
  {key:"infantry", label:"步兵", symbol:"步", low:6.783549361660658, median:15.547703180212014, base:26.33417700510353, unit:"%"},
  {key:"ifv", label:"步战", symbol:"战", low:0, median:2.949852507374631, base:13.70388713052538, unit:"%"},
  {key:"tank", label:"装甲", symbol:"装", low:0, median:11.61524500907441, base:24.091661615106798, unit:"%"},
  {key:"artillery", label:"火炮", symbol:"炮", low:0, median:5.825731222314142, base:15.75657693951047, unit:"%"},
  {key:"airDefense", label:"防空", symbol:"防", low:3.2090112640801007, median:10.032102728731942, base:19.71939394639825, unit:"%"},
  {key:"helicopter", label:"直升机", symbol:"直", low:0, median:9.286463798530955, base:19.172324990280956, unit:"%"},
  {key:"jet", label:"固定翼", symbol:"空", low:4.79708119857165, median:22.779043280182233, base:47.3032252160011, unit:"%"},
];
export function validRadarAxis(axis: RadarAxis) {
  const low = axis.low;
  return Number.isFinite(low) && low >= 0 &&
    (axis.median == null || (Number.isFinite(axis.median) && axis.median >= low && axis.median <= axis.base)) && Number.isFinite(axis.base) && axis.base > low &&
    Number.isFinite(Number.MAX_SAFE_INTEGER / (axis.base-low)) && (axis.unit !== "%" || axis.base <= 100);
}

export function baseKey(axis: RadarAxis) {
  return axis.median != null ? axis.key+".valueReference" : axis.key+".high";
}

export function calibratedAxes<T extends RadarAxis>(axes: T[], saved: Record<string, number>): T[] {
  return axes.map(axis => {
    const candidate = {...axis};
    if (axis.median != null) {
      candidate.median = saved[baseKey(axis)] ?? axis.median;
    } else {
      candidate.base = saved[baseKey(axis)] ?? axis.base;
      candidate.low = saved[axis.key+".low"] ?? axis.low;
    }
    return validRadarAxis(candidate) ? candidate : axis;
  });
}

export function referenceValue(axis: RadarAxis) {
  return axis.median ?? (axis.low + axis.base) / 2;
}

export function axisRatio(axis: RadarAxis, value: number) {
  const { low, median, base } = axis;
  if (median == null) return Math.max(0, value - low) / (base - low);

  // When two quantiles coincide, a value at the reference belongs on the reference ring.
  if (value === median) return 0.5;
  if (value < median) {
    if (median === low) return 0;
    return 0.5 * (Math.max(0, value - low) / (median - low));
  }
  // A custom reference at P90 continues above it with the slope of the lower half.
  const upperSpan = base === median ? median - low : base - median;
  return 0.5 + 0.5 * ((value - median) / upperSpan);
}

export function leadingPreference(stats: UnitPreference | undefined) {
  if (!stats?.games) return null;
  let best: {symbol: string; label: string; percent: number; threshold: number; ratio: number} | null = null;
  for (const axis of preferenceAxes) {
    const percent = stats.percents[axis.key] ?? 0;
    if (!(percent > axis.base)) continue;
    const ratio = percent / axis.base;
    // 浮点舍入产生的微小差异视为并列，沿用雷达图的兵种顺序。
    if (!best || ratio - best.ratio > 1e-12 * Math.max(ratio, best.ratio)) {
      best = {symbol: axis.symbol, label: axis.label, percent, threshold: axis.base, ratio};
    }
  }
  return best;
}
const playing = (f: PlayerFight) => f.mode === "ranked" && (f.team === "alpha" || f.team === "bravo");
export function playerAverages(fights: PlayerFight[]) {
  const combat = combatAxes.map(() => 0);
  const preferences = preferenceAxes.map(() => 0);
  let games = 0, preferenceGames = 0, efficiencyGames = 0;
  for (const f of fights.filter(playing)) {
    const values = preferenceAxes.map(axis => f.composition.find(c => c.class === axis.key)?.value ?? 0);
    const eligible = values.reduce((sum, value) => sum + value, 0);
    if (eligible > 0) {
      preferenceGames++;
      values.forEach((value, i) => { preferences[i] += (value / eligible) * 100; });
    }
    const total = f.composition.reduce((sum,c) => sum+c.count,0);
    const perf = f.performance;
    if (!total || !perf) continue;
    games++;
    combat[0] += perf.kills;
    combat[1] += perf.objectives;
    combat[2] += 100*Math.max(0,1-perf.losses/total);
    if (perf.spawnedScore != null && perf.spawnedScore >= 0 && f.durationSecs != null && f.durationSecs > 0) {
      combat[3] += perf.spawnedScore * 60 / f.durationSecs;
      efficiencyGames++;
    }
  }
  return {
    games, efficiencyGames,
    combat:combat.map((n,i) => {
      const samples = i === 3 ? efficiencyGames : games;
      return samples ? n/samples : null;
    }),
    preferenceGames, preferences:preferences.map(n => preferenceGames ? n/preferenceGames : 0),
  };
}

export function preferredModels(fights: PlayerFight[], opening: boolean) {
  const recent = fights.filter(playing).slice(0,20);
  const models = new Map<number, { unit: OpeningUnit; games: number; score: number }>();
  let samples = 0, totalScore = 0;
  for (const fight of recent) {
    const units = opening ? fight.opening : fight.deployedUnits;
    if (units == null || (!opening && fight.modelValues == null)) continue;
    samples++;
    const seen = new Set<number>();
    for (const unit of units) {
      if (seen.has(unit.id)) continue;
      const score = opening ? 0 : fight.modelValues?.[unit.id] ?? 0;
      if (!opening && score <= 0) continue;
      const entry = models.get(unit.id) ?? {unit, games:0, score:0};
      entry.games++;
      seen.add(unit.id);
      entry.score += score;
      totalScore += score;
      models.set(unit.id, entry);
    }
  }
  const top = [...models.values()].sort((a,b) => (opening ? b.games-a.games : b.score-a.score)
    || a.unit.name.localeCompare(b.unit.name) || a.unit.id-b.unit.id).slice(0,5);
  return { samples, totalScore, top };
}
