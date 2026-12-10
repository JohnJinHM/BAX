import { tr } from "../i18n/vue";
import type { MatchView } from "./bindings/MatchView";
import type { OverlayItem, RosterGroup } from "./roster";

export type RosterSide = "ally" | "enemy";
export type RosterCountry = "us" | "ru" | null;
export interface RosterLineup {
  sides: Record<number, RosterSide>;
  /** Exact connection-log names, including those whose account lookup hasn't returned. */
  names: Record<string, RosterSide>;
  allyCountry: RosterCountry;
  enemyCountry: RosterCountry;
}
export type LineupRow = Extract<OverlayItem, { kind: "player" }>;
export type RosterMoves = Pick<RosterLineup, "names" | "sides">;
export const autoRosterLineup = (): RosterLineup => ({ sides: {}, names: {}, allyCountry: null, enemyCountry: null });
export const copyRosterLineup = (l: RosterLineup): RosterLineup => ({ ...l, sides: { ...l.sides }, names: { ...l.names } });
export const manualRosterLineup = (l: RosterLineup) =>
  !!(l.allyCountry || l.enemyCountry || Object.keys(l.sides).length || Object.keys(l.names).length);
export const countryField = (side: RosterSide) => side === "ally" ? "allyCountry" : "enemyCountry";
export const sideOfTone = (tone: RosterGroup["tone"]) => tone === "mine" ? "ally" : tone === "enemy" ? "enemy" : null;
export function rosterLineupKey(m: MatchView | null, selectedFile: boolean): string {
  return !m || selectedFile || m.phase === "ended" || m.connection !== "connected" ||
    (m.rosterKnown && m.selfTeam !== "alpha" && m.selfTeam !== "bravo") ? "" : `${m.matchId}:${m.discoveredAt}`;
}
export const movableRosterRow = (r: LineupRow) => !r.player?.isSelf && r.player?.team !== "spectators";
const fold = (s: string | null) => s?.trim().toLowerCase();
function defaultSide(m: MatchView, row: LineupRow): RosterSide | null {
  const p = row.player;
  if (p?.isSelf) return "ally";
  if (!m.rosterKnown || !p || (p.team !== "alpha" && p.team !== "bravo")) return null;
  return p.team === m.selfTeam ? "ally" : "enemy";
}
// A profile can contain a renamed player, or someone else's nickname. Only a unique log name
// can carry a pending assignment across the transition to an identified account.
function assignedLogName(m: MatchView, l: RosterMoves, row: { name: string; player: { logName: string | null } | null }): string | undefined {
  if (!row.player) return Object.hasOwn(l.names, row.name) ? row.name : undefined;
  const k = fold(row.player.logName);
  if (!k || m.players.filter(p => fold(p.logName) === k).length !== 1 ||
    m.connectingNames.filter(n => fold(n) === k).length > 1) return;
  const keys = Object.keys(l.names).filter(n => fold(n) === k);
  return keys.length === 1 ? keys[0] : undefined;
}
function rowSide(m: MatchView, l: RosterLineup, row: LineupRow, remembered?: ReadonlySet<number>): RosterSide | null {
  if (!movableRosterRow(row)) return defaultSide(m, row);
  if (row.player && Object.hasOwn(l.sides, row.player.id)) return l.sides[row.player.id];
  const n = assignedLogName(m, l, row);
  if (n !== undefined) return l.names[n];
  if (!m.rosterKnown && row.player && remembered?.has(row.player.id)) return "ally";
  return defaultSide(m, row);
}

/** Only promote nickname gestures to persistent memory once this match resolves a unique log identity. */
export function resolveRosterMoves(m: MatchView, moves: RosterMoves) {
  const sides = { ...moves.sides }, names = { ...moves.names };
  for (const p of m.players) {
    if (p.isSelf || p.team === "spectators" || !p.logName) continue;
    const match = assignedLogName(m, moves, { name: p.logName, player: p });
    if (match !== undefined) {
      if (!Object.hasOwn(sides, p.id)) sides[p.id] = names[match];
      delete names[match];
    }
  }
  return { sides, names };
}
export function moveRosterRow(m: MatchView, l: RosterLineup, row: LineupRow, side: RosterSide): RosterLineup {
  if (!movableRosterRow(row)) return l;
  if (!row.player) return { ...l, names: { ...l.names, [row.name]: side } };
  const next = copyRosterLineup(l);
  const name = assignedLogName(m, l, row);
  if (name !== undefined) delete next.names[name];
  if (side === defaultSide(m, row)) delete next.sides[row.player.id];
  else next.sides[row.player.id] = side;
  return next;
}

/** Local view only. Preserve row identity and original automatic groups outside an edit or override. */
export function projectRosterLineup(m: MatchView | null, items: OverlayItem[], l: RosterLineup, editing: boolean, remembered?: ReadonlySet<number>): OverlayItem[] {
  if (!m || (!editing && !manualRosterLineup(l))) return items;
  const rows = items.filter((i): i is LineupRow => i.kind === "player");
  const blocks = new Map<string, LineupRow[]>([["ally", []], ["enemy", []], ["waiting", []], ["spectators", []]]);
  for (const row of rows) {
    const side = row.player?.team === "spectators" ? "spectators" : rowSide(m, l, row, remembered) ?? "waiting";
    blocks.get(side)!.push(row);
  }
  const out: OverlayItem[] = [];
  for (const [side, members] of blocks) {
    if (!members.length && side !== "ally" && side !== "enemy") continue;
    const tone = side === "ally" ? "mine" : side === "enemy" ? "enemy" : "waiting";
    const title = side === "ally" ? tr("我方") : side === "enemy" ? tr("敌方") : side === "spectators" ? tr("旁观者") : tr("待分队");
    const knownTeam = side === "ally" ? m.selfTeam : m.selfTeam === "bravo" ? "alpha" : "bravo";
    const key = m.rosterKnown && (side === "ally" || side === "enemy") ? knownTeam ?? side : side;
    const players = members.flatMap(row => row.player ? [row.player] : []);
    const ratings = players.flatMap(p => p.profile?.rating != null ? [p.profile.rating] : []);
    const group = { key, tone, title, count: members.length, players, rated: ratings.length,
      averageValue: ratings.length ? ratings.reduce((a, b) => a + b, 0) / ratings.length : null } satisfies RosterGroup;
    out.push({ kind: "head", key: `head:${key}`, group, tone, count: members.length },
      ...members.map((row): LineupRow => ({ ...row, tone })));
  }
  return out;
}
