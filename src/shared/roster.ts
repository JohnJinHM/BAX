import type { MatchView } from './bindings/MatchView';
import type { PlayerView } from './bindings/PlayerView';
import type { Team } from './bindings/Team';

import type { PlayerLabel } from './bindings/PlayerLabel';
import type { BadgeProfile } from './bindings/BadgeProfile';

/** Starfall 的游戏账号；改名后仍按同一名玩家识别。 */
export const authorPlayerId = 52102;

export function playerLabels(id: number | undefined, labels: MatchView["labels"] | undefined): PlayerLabel[] {
  const existing = id == null ? [] : labels?.[id] ?? [];
  return id === authorPlayerId ? [{ symbol: "作", detail: "是作者哟=w=" }, ...existing] : existing;
}

/** 档案列表与详情共用本局已确认的资料，未命中时使用本地记录。 */
export function archiveBadges(id: number, match: MatchView | null | undefined,
  cached?: Pick<BadgeProfile, "level" | "rating"> | null, traceCount?: number | null) {
  const player = match?.players.find(p => p.id === id);
  return {
    labels: playerLabels(id, match?.labels),
    profile: player?.profile ?? cached ?? null,
    traceCount: player?.traceCount ?? traceCount ?? null,
  };
}

/** Rendering only: matching and identity authority remain in the Rust engine. */
export type RosterRow = Omit<PlayerView, 'name'> & {
  name: string;
  key: string;
  labels: PlayerLabel[];
  displayLevel: number | null;
};
export interface RosterGroup {
  key: string;
  title: string;
  tone: 'mine' | 'enemy' | 'alpha' | 'bravo' | 'waiting';
  players: RosterRow[];
  averageValue: number | null;
  rated: number;
  count: number;
}
function group(key: string, title: string, tone: RosterGroup['tone'], players: RosterRow[]): RosterGroup {
  const ratings = players.flatMap(p => p.profile?.rating != null ? [p.profile.rating] : []);
  return { key, title, tone, players, count: players.length, rated: ratings.length,
    averageValue: ratings.length ? ratings.reduce((a, b) => a + b, 0) / ratings.length : null };
}
export function currentRelations(match: MatchView | null | undefined) {
  const relations = new Map<number, "队友" | "对手">();
  if (!match?.rosterKnown || match.phase === "ended" || (match.selfTeam !== "alpha" && match.selfTeam !== "bravo")) return relations;
  for (const p of match.players) {
    if (!p.isSelf && (p.team === "alpha" || p.team === "bravo")) {
      relations.set(p.id, p.team === match.selfTeam ? "队友" : "对手");
    }
  }
  return relations;
}

function confirmed(p: PlayerView, labels: MatchView["labels"]): RosterRow {
  return { ...p, labels: playerLabels(p.id, labels), name: p.name?.trim() || p.logName?.trim() || '资料读取中', key: `player-${p.id}`,
    displayLevel: p.profile?.level ?? null };
}
export function rosterGroups(m: MatchView | null): RosterGroup[] {
  if (!m) return [];
  if (m.rosterKnown) {
    const order: Team[] = m.selfTeam === 'bravo' ? ['bravo', 'alpha', 'spectators'] : ['alpha', 'bravo', 'spectators'];
    return order.map(team => {
      const mine = m.selfTeam === 'alpha' || m.selfTeam === 'bravo';
      const title = team === 'spectators' ? '旁观者' : mine ? (team === m.selfTeam ? '我方' : '敌方') : team === 'alpha' ? 'Alpha' : 'Bravo';
      const tone = team === 'spectators' ? 'waiting' : mine ? (team === m.selfTeam ? 'mine' : 'enemy') : team;
      return group(team, title, tone, m.players.filter(p => p.team === team).map(p => confirmed(p,m.labels)));
    }).filter(g => g.count);
  }
  const rows = m.players.map(p => confirmed(p, m.labels));
  const assigned = new Set<number>();
  const groups: RosterGroup[] = [];
  for (const ids of m.inferredParties ?? []) {
    const party = rows.filter(p => ids.includes(p.id) && !assigned.has(p.id));
    if (party.length < 2) continue;
    party.forEach(p => assigned.add(p.id));
    groups.push(group(`party-${ids.join('-')}`, `推测同队 ${groups.length + 1}`, 'waiting', party));
  }
  const rest = rows.filter(p => !assigned.has(p.id));
  if (rest.length) groups.push(group('waiting', '待分队', 'waiting', rest));
  return groups;
}
