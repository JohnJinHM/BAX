import { specializationName, tr } from "../../i18n/vue";
import type { CareerSummary } from "../../shared/bindings/CareerSummary";
import type { MatchReportView } from "../../shared/bindings/MatchReportView";
import type { PlayerDetail } from "../../shared/bindings/PlayerDetail";
import type { PlayerFight } from "../../shared/bindings/PlayerFight";
import type { PlayerReport } from "../../shared/bindings/PlayerReport";
import type { StudyRow } from "../../shared/bindings/StudyRow";
import { count, minutes, mmss, percent, rating, ratio, teamNames } from "../../shared/format";
import { playerAverages, unitPreferenceSections } from "../../shared/player-analysis";
import { eloSeries, performanceStats, type PerformanceStats, type RadarValues } from "../career/performance";
import { careerFilter, careerStats } from "../career/model";
import { killLoss, matchPerformance, matchStats } from "../report/performance";
import { unitName } from "../unit-labels";
import { publicMap } from "./export";
import { dayBoundary, localDay } from "./filters";
import { metricLabel, ratingLabel, studyLabels, winRateLabel } from "./labels";

export { drawCard } from "./poster";

type Metric = { label: string; value: string; samples?: number };
type ListKey = "units" | "opening" | "specs" | "peers" | "recent";
export type ShareOption = "name" | "overview" | ListKey;
type Ranking = { key: ListKey; title: string; hint: string; rows: Metric[] };
export type ShareCard = {
  heading: string; period: string; winRate: number | null;
  before: number | null; after: number | null; delta: number | null; trend: number[];
  metrics: Metric[]; radar?: RadarValues;
  nickname?: string; overview?: Metric[]; lists?: Ranking[];
} & ({ kind: "player" } | {
  kind: "career" | "match"; title: string; detail: string; result: string; record: string; kd: string;
});

export function canShareReport(row: StudyRow | null) {
  return row?.report.state === "ready" && row.selfId != null && !!row.selfTeam && row.selfTeam !== "spectators";
}

export function shareFilter(accountId: number, start: string, end: string) {
  const filter = careerFilter(accountId, 0);
  if (!start && !end) return filter;
  const from = dayBoundary(start), to = dayBoundary(end, true);
  return from != null && to != null && from < to ? { ...filter, from, to } : null;
}

function integer(n: number | null) {
  return n == null ? null : Math.round(n) || 0;
}

function columns() {
  return [tr("摧毁"), tr("摧毁分"), tr("损失分"), tr("损失"), tr("占点"), tr("补给队友") + " (kg)"];
}

function trendFields(trend: number[]) {
  // 归档可能有断档，标注的是图上两个端点的差。
  const before = integer(trend[0] ?? null), after = integer(trend.at(-1) ?? null);
  const delta = trend.length > 1 && before != null && after != null ? after - before : null;
  return { before, after, delta, trend };
}

function matchCard(map: string | null, at: number | null, ms: number | null, mode: StudyRow["mode"],
  team: StudyRow["selfTeam"], result: string, p: PerformanceStats | null,
  before: number | null, after: number | null, delta: number | null): ShareCard {
  const values = [p?.kills, p?.destructionScore, p?.lossScore, p?.losses, p?.objectives, p?.suppliedAllies];
  return {
    kind: "match", heading: tr("单场战报"), title: publicMap(map) ?? tr("地图未知"),
    period: at == null ? tr("时间未知") : localDay(at),
    record: [tr(studyLabels.mode[mode]), team && teamNames[team]].filter(Boolean).join("  /  "),
    detail: ms == null ? tr("时长未知") : mmss(ms),
    winRate: null, result, kd: ratio(killLoss(p?.kills, p?.losses)),
    before: integer(before), after: integer(after), delta: integer(delta), trend: [],
    metrics: columns().map((label, i) => ({ label, value: ratingLabel(values[i]) })),
  };
}

export function reportCard(r: StudyRow | null, owner?: PlayerReport): ShareCard | null {
  if (!r || !canShareReport(r)) return null;
  const stats = owner && owner.id === r.selfId && owner.team === r.selfTeam ? matchStats(owner) : r.performance;
  return matchCard(r.map, r.at, r.durationMs, r.mode, r.selfTeam, tr(studyLabels.outcome[r.outcome]),
    stats, r.ratingBefore, r.ratingAfter, r.ratingDelta);
}

// 参赛者视角只取当前行和本局分析，不借用归档账号的胜负、ELO 或雷达。
export function participantCard(player: PlayerReport, view: MatchReportView, map: string | null): ShareCard {
  const { stats, result, before, elo, delta, radar } = matchPerformance(player, view);
  const { startTime = null, durationSecs = null } = view.analysis ?? {};
  return {
    ...matchCard(map, startTime, durationSecs == null ? null : durationSecs * 1000, view.mode,
      player.team, result, stats, before, elo, delta),
    radar,
  };
}

export function careerCard(s: CareerSummary): ShareCard | null {
  const { filter, totals: t, performance: p } = s;
  if (!t.total || filter.accountId == null) return null;
  const avg = performanceStats(s);
  const values = [avg.kills, avg.destructionScore, avg.lossScore, avg.losses, avg.objectives, avg.suppliedAllies];
  const n = t.performanceSamples;
  const counts = [n, p.destructionScoreSamples, p.lossScoreSamples, n, n, n];
  return {
    kind: "career", heading: tr("排位战绩"), title: tr("{0} 场", t.total),
    period: filter.from != null && filter.to != null
      ? localDay(filter.from) + "  –  " + localDay(filter.to - 1) : tr("全部时间"),
    detail: tr("已判胜负 {0}", careerStats(t).decided),
    record: tr("{0} 胜 {1} 负 {2} 平", t.wins, t.losses, t.draws),
    winRate: t.winRate, result: winRateLabel(t.winRate, true), kd: ratio(killLoss(p.kills, p.losses)),
    ...trendFields(eloSeries(s.ratings).map(point => point.value)),
    metrics: columns().map((label, i) => ({
      label, value: metricLabel(values[i], i === 4 || i === 0 || i === 3 ? 1 : 0), samples: counts[i],
    })),
    radar: { combat: s.radar.combat, preferences: s.radar.preferences.map(v => s.radar.preferenceGames ? v : null) },
  };
}

function rankedMetrics({ profile: p }: PlayerDetail): Metric[] {
  return [
    { label: "ELO", value: rating(p?.rating) },
    { label: tr("等级"), value: count(p?.level) },
    { label: tr("排名"), value: count(p?.rank) },
    { label: tr("排位场次"), value: count(p?.ratingGames) },
    { label: tr("胜率"), value: percent(p?.ranked?.winRate) },
    { label: "K/D", value: ratio(p?.ranked?.killLossRatio) },
    { label: tr("离场"), value: count(p?.ranked?.leaves) },
    { label: tr("场均时长"), value: minutes(p?.ranked?.averageMinutes) },
  ];
}

export function playerCard(detail: PlayerDetail, fights: PlayerFight[]): ShareCard {
  const stats = playerAverages(fights);
  const history = eloSeries(detail.matchRatings).map(p => p.value);
  const trend = history.length ? history : detail.history.flatMap(p => p.rating == null ? [] : [p.rating]);
  return {
    kind: "player", heading: tr("玩家档案"), period: tr("排位总览"),
    winRate: detail.profile?.ranked?.winRate ?? null,
    ...trendFields(trend), metrics: rankedMetrics(detail),
    radar: { combat: stats.combat, preferences: stats.preferences.map(n => stats.preferenceGames ? n : null) },
  };
}

// 先生成可选的公开字段，绘制和无障碍描述只接收勾选后的子集。没有昵称时不回退到 ID。
export function playerExtras(detail: PlayerDetail | null, fights: PlayerFight[], nickname?: string | null) {
  const lists: Ranking[] = unitPreferenceSections(fights).map(s => ({
    key: s.opening ? "opening" : "units", title: s.title,
    hint: [s.scope, tr("{0} 场", s.samples)].join(" · "),
    rows: s.top.map(({ unit, games, score }) => ({
      label: unitName(unit.name), value: s.opening ? percent(games / s.samples) : tr("{0} 分", count(score)),
    })),
  }));
  lists.push({
    key: "specs", title: tr("专精使用"), hint: tr("场次"),
    rows: (detail?.profile?.favoriteSpecs ?? []).slice(0, 5).map(s => ({
      label: specializationName(s.name), value: tr("{0} 场", s.games),
    })),
  }, {
    key: "peers", title: tr("同场玩家"), hint: tr("同场次数"),
    rows: (detail?.coPlayers ?? []).filter(p => p.name?.trim()).slice(0, 5).map(p => ({
      label: p.name!, value: tr("{0} 场", p.games),
    })),
  }, {
    key: "recent", title: tr("近期排位"), hint: tr("ELO 变化"),
    rows: fights.filter(f => f.mode === "ranked" && (f.team === "alpha" || f.team === "bravo")).slice(0, 5)
      .map(f => ({
        label: publicMap(f.map) ?? tr("地图未知"),
        value: (f.isDraw ? tr("平局") : f.won == null ? tr("未判定") : f.won ? tr("胜利") : tr("失败"))
          + "  " + ratingLabel(integer(f.ratingDelta), true),
      })),
  });
  return {
    nickname: (nickname ?? detail?.name ?? detail?.logName)?.trim(),
    overview: detail?.profile ? rankedMetrics(detail) : undefined,
    lists: lists.filter(list => list.rows.length),
  };
}

export function customizeCard(card: ShareCard, extra: ReturnType<typeof playerExtras>, selected: ShareOption[]): ShareCard {
  return {
    ...card,
    nickname: selected.includes("name") ? extra.nickname : undefined,
    overview: card.kind !== "player" && selected.includes("overview") ? extra.overview : undefined,
    lists: extra.lists.filter(list => selected.includes(list.key)),
  };
}
