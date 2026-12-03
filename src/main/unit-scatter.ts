import type { PlayerReport } from "../shared/bindings/PlayerReport";
import type { Team } from "../shared/bindings/Team";
import type { UnitRow } from "../shared/bindings/UnitRow";

export interface ScorePoint {
  cost: number;
  score: number;
  count: number;
  team: Team | "mixed" | null;
  units: Map<string, { player: string; name: string; count: number }>;
}

export function unitScatter(players: PlayerReport[], matches: (unit: UnitRow) => boolean, includeRefunded: boolean) {
  const points = new Map<string, ScorePoint>();
  let eligible = 0, plotted = 0, sum = 0;
  for (const player of players) {
    for (const unit of player.units) {
      if (!matches(unit)) continue;
      eligible += unit.count - (includeRefunded ? 0 : unit.refunded);
      for (const sample of unit.scoredDeployments) {
        if (sample.cost == null || (!includeRefunded && sample.refunded)) continue;
        const { cost, destructionScore: score } = sample;
        const key = cost + "/" + score;
        let point = points.get(key);
        if (!point) {
          point = { cost, score, count: 0, team: player.team, units: new Map() };
          points.set(key, point);
        }
        if (point.team !== player.team) point.team = "mixed";
        point.count++;
        const model = JSON.stringify([player.id, unit.unitId, unit.unitName]);
        const detail = point.units.get(model);
        if (detail) detail.count++;
        else point.units.set(model, { player: player.name ?? `ID ${player.id}`, name: unit.unitName, count: 1 });
        plotted++;
        sum += score;
      }
    }
  }
  return { points: [...points.values()].sort((a,b) => b.score - a.score || a.cost - b.cost),
    eligible, plotted, average: plotted ? sum / plotted : null };
}
