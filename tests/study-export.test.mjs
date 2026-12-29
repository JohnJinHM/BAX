import test from 'node:test';
import assert from 'node:assert/strict';
import { effectScope, nextTick, shallowRef } from 'vue';
import { loadTs } from './load-ts.mjs';

const exportsApi = () => loadTs('../src/main/study/export.ts');
const share = () => loadTs('../src/main/study/share.ts');
const { createStudyDemo } = loadTs('../src/dev/study.ts');
const demo = createStudyDemo(new URLSearchParams(), () => false);
const remote = demo.page({ matchId: 8999557 }).rows[0];
const row = { ...remote, selfId: 707123, map: '里加机场', selfTeam: 'bravo', outcome: 'win', ratingDelta: -2,
  performance: { ...remote.performance, kills: 0, destructionScore: null, lossScore: 0 },
  journal: { favorite: true, queue: 'party', note: 'Secret', tags: ['Sensitive'], bookmarks: [{ atSeconds: 45, note: 'Private' }] } };
const page = { filter: { personal: true, accountId: row.selfId, player: 885566, tag: 'Sensitive', hasReplay: false },
  rows: [row], total: 121 };

test('CSV uses every result of the resolved query, including archive-only rows and the match number for local lookup', async () => {
  const { exportCsv } = exportsApi();
  const all = Array.from({ length: 121 }, (_, i) => ({ ...row, matchId: 8999557 + i }));
  const csv = await exportCsv(page, { studyExport: async f => {
    assert.deepEqual(f, { personal: true, accountId: 707123, player: 885566, tag: 'Sensitive', hasReplay: false });
    return all;
  } });
  const lines = csv.trimEnd().split('\r\n');
  const exportedCount = lines.length - 1;
  assert.equal(exportedCount,121);
  assert.equal(csv[0], '\ufeff');
  assert.match(lines[1], /8999557/);
  assert.match(lines.at(-1), /8999677/);
  assert.match(lines[1], /里加机场/);
  assert.match(lines[1], /仅远端战报/);
  assert.match(lines[1], /"-2"/);
  assert.doesNotMatch(csv, /Secret|Sensitive|Private|707123|885566|组排|Starling/);
});

test('CSV escapes commas, quotes and newlines, guards formula prefixes after whitespace and keeps real zero', () => {
  const { csvCell } = exportsApi();
  assert.equal(csvCell('港口, "午后"\r\n⭐'), '"港口, ""午后""\r\n⭐"');
  for (const text of ['=1+1', ' +cmd', '\t-7', '\n@x', '\u00a0＝SUM(A:A)', '\ufeff+1']) {
    assert.equal(csvCell(text), '"' + "'" + text + '"');
  }
  assert.equal(csvCell(0), '"0"');
  assert.equal(csvCell(null), '""');
  assert.equal(csvCell(-5.5), '"-5.5"');
});

test('CSV omits custom scenario titles and private report diagnostics', async () => {
  const { exportCsv } = exportsApi();
  const item = { ...row, map: 'Private 707123', mode: 'custom', report: { state: 'gaveUp', lastError: 'Secret' } };
  const csv = await exportCsv({ ...page, total: 1 }, { studyExport: async () => [item] });
  assert.doesNotMatch(csv, /Private|707123|Secret/);
  assert.match(csv, /已停止获取/);
});

test('CSV aborts an outdated result count or a personal export from another account', async () => {
  const { exportCsv } = exportsApi();
  await assert.rejects(exportCsv(page, { studyExport: async () => [row] }));
  await assert.rejects(exportCsv({ ...page, total: 1 }, { studyExport: async () => [{ ...row, selfId: 9002 }] }));
});

test('sharing keeps only public fields, separates zero from missing, and excludes unverified and custom titles', () => {
  const { reportCard } = share();
  const card = reportCard(row);
  assert.match(JSON.stringify(card), /里加机场/);
  assert.match(JSON.stringify(card), /胜利/);
  assert.deepEqual(card.metrics.slice(0, 3).map(m => m.value), ['0', '–', '0']);
  assert.doesNotMatch(JSON.stringify(card), /8999557|707123|Secret|Sensitive|Private|Starling/);
  for (const mode of ['ranked', 'custom', 'pve', 'unknown']) {
    assert.doesNotMatch(JSON.stringify(reportCard({ ...row, map: 'Secret', mode })), /Secret/);
    assert.match(JSON.stringify(reportCard({ ...row, map: 'Riga Airport', mode })), /Riga Airport/);
  }
  for (const item of [null, { ...row, selfTeam: 'spectators' }, { ...row, selfId: null }, { ...row, report: { state: 'pending' } }]) {
    assert.equal(reportCard(item), null);
  }
});

test('rounding cannot turn a nonempty subset of wins into a perfect or winless record', () => {
  const { careerStats } = loadTs('../src/main/career/model.ts');
  const { careerCard } = share();
  const sample = demo.career({ accountId: 202 });
  for (const [winRate, expected, display = expected] of [[0, '0%'], [1, '100%'], [null, '–'],
    [1 / 250, '<1%', '0.4%'], [249 / 250, '>99%', '99.6%'], [10021 / 10066, '>99%', '99.6%'],
    [.6715, '67%', '67.2%'], [.989, '99%', '98.9%'], [.00001, '<1%', '<0.1%'], [.99999, '>99%', '>99.9%']]) {
    const totals = { ...sample.totals, winRate };
    assert.equal(careerStats(totals).winRate, expected);
    assert.equal(careerCard({ ...sample, totals }).result, display);
  }
});

test('career image covers the chosen range, decided sample, sparse metrics and anonymous ranked totals', () => {
  const { careerCard } = share();
  const summary = demo.career({ accountId: 202 });
  summary.filter.from = +new Date(2026, 1, 1);
  summary.filter.to = +new Date(2026, 2, 1);
  summary.performance.destructionScoreSamples = 0;
  summary.performance.lossScoreSamples = 3;
  summary.performance.lossScore = 21;
  const card = careerCard(summary);
  assert.match(card.period, /2026-02-01.*2026-02-28/);
  assert.match(card.title, /8 场/);
  assert.match(card.detail, /已判胜负 7/);
  assert.deepEqual(card.metrics.slice(1, 3).map(m => [m.value, m.samples]), [['–', 0], ['7', 3]]);
  assert.doesNotMatch(JSON.stringify(card), /8999557|Starling|Ash|Review/);
  assert.equal(careerCard({ ...summary, filter: { ...summary.filter, accountId: null } }), null);
});

test('filter options follow a late initial page and never display results from a previous account', async () => {
  const { useStudyFacets } = loadTs('../src/main/study/facets.ts');
  const scope = effectScope();
  const visible = shallowRef(true), account = shallowRef('all'), initial = shallowRef();
  const pending = [];
  const state = scope.run(() => useStudyFacets(visible, account, () => 'all', () => initial.value, {
    studyPage: () => new Promise(resolve => pending.push(resolve)),
  }));
  try {
    initial.value = { maps: ['首场'], accounts: [] }; await nextTick();
    assert.deepEqual(state.facets.value.maps, ['首场']);
    account.value = 101; await nextTick();
    assert.equal(state.facets.value, undefined);
    account.value = 102; await nextTick();
    pending.at(-1)({ facets: { maps: ['新号'] } }); await nextTick();
    pending.at(-2)({ facets: { maps: ['旧号'] } }); await nextTick();
    assert.deepEqual(state.facets.value.maps, ['新号']);
    visible.value = false; await nextTick();
    assert.equal(state.facets.value, undefined);
  } finally { scope.stop(); }
});

test('desktop save passes a format and payload only, and distinguishes cancellation from failure and success', async () => {
  const { saveLocal } = loadTs('../src/main/study/save.ts');
  const requests = [];
  globalThis.isTauri = true;
  globalThis.window = { __TAURI_INTERNALS__: { invoke: async (cmd, data) => {
    requests.push({ cmd, data });
    if (data.kind === 'csv') throw Error('failure');
    return data.kind === 'notes';
  } } };
  try {
    assert.equal(await saveLocal('notes', '复盘'), 'saved');
    assert.equal(await saveLocal('player', 'data:image/png;base64,iVBORw0KGgo='), 'cancelled');
    assert.equal(await saveLocal('match', 'data:image/png;base64,iVBORw0KGgo='), 'cancelled');
    await assert.rejects(saveLocal('csv', 'csv'), /failure/);
    assert.deepEqual(requests.slice(0, 3), [
      { cmd: 'save_local_export', data: { kind: 'notes', content: '复盘' } },
      { cmd: 'save_local_export', data: { kind: 'player', content: 'iVBORw0KGgo=' } },
      { cmd: 'save_local_export', data: { kind: 'match', content: 'iVBORw0KGgo=' } },
    ]);
  } finally {
    delete globalThis.isTauri;
    delete globalThis.window;
  }
});

test('share dates include the final local day and retain the resolved ranked account', () => {
  const { shareFilter } = share();
  assert.deepEqual(shareFilter(202, '2026-03-08', '2026-03-08'), {
    accountId: 202, personal: true, mode: 'ranked', from: +new Date(2026, 2, 8), to: +new Date(2026, 2, 9),
  });
  assert.deepEqual(shareFilter(202, '', ''), { accountId: 202, personal: true, mode: 'ranked' });
  assert.equal(shareFilter(202, '', '2026-03-08'), null);
  assert.equal(shareFilter(202, '2026-03-09', '2026-03-08'), null);
});

test('the anonymous poster uses two radars and integer ELO for both scopes', () => {
  const { careerCard, reportCard, drawCard } = share();
  const summary = demo.career({ accountId: 202 });
  summary.ratings = [{ matchId: 8999557, before: 2100.2, after: 2110.9, at: 123 }];
  const career = careerCard(summary);
  assert.equal(career.delta, 11, "the trend annotates the displayed endpoints, including when recorded matches have gaps");
  const match = reportCard({ ...row, ratingAfter: 2110.9, ratingBefore: 2100.2, ratingDelta: 10.7 });
  const sparse = reportCard({ ...row, ratingAfter: null, ratingBefore: 2100.2 });
  for (const card of [career, match, sparse]) {
    const texts = [];
    const context = new Proxy({
      measureText: text => ({width:text.length * 10}),
      fillText: text => texts.push(text),
      createLinearGradient: () => ({ addColorStop() {} }),
    }, { get: (o, k) => o[k] ?? (() => {}) });
    const canvas = { getContext: () => context };
    drawCard(canvas, card, { radar: card === sparse ? undefined : summary.radar });
    assert.deepEqual([canvas.width, canvas.height], [1200, 720]);
    const output = texts.join(' ').replaceAll(',', '');
    assert.doesNotMatch(output, /8999557|707123|Secret|Sensitive|Private|Starling|undefined|NaN|Infinity|2100[.]2|2110[.]9/);
    for (const label of ['BAX', '作战效能', '单位偏好', card.result, '2100']) assert.ok(output.includes(label), label);
    if (card !== sparse) assert.match(output, /2111/);
    if (card.kind === "career") assert.match(output, /ELO 走势/);
  }
});

test('the poster bar is the exact period win rate, absent on single matches and periods without decisions', () => {
  const { careerCard, reportCard, drawCard } = share();
  const summary = demo.career({ accountId: 202 });
  function bar(card) {
    const widths = [];
    const context = new Proxy({
      measureText: text => ({width:text.length * 10}),
      roundRect(x, y, w) { if (y === 696) widths.push(w); },
      createLinearGradient: () => ({ addColorStop() {} }),
    }, { get: (o, k) => o[k] ?? (() => {}) });
    drawCard({ getContext: () => context }, card);
    return widths;
  }
  assert.deepEqual(bar(careerCard(summary)), [1104, 1104 * (5 / 7)]);
  assert.deepEqual(bar(reportCard(row)), []);
  assert.deepEqual(bar(careerCard({ ...summary, totals: {...summary.totals, winRate: null} })), []);
  assert.deepEqual(bar(careerCard({ ...summary, totals: {...summary.totals, winRate: 0} })), [1104]);
});

test('K/D uses unit totals, including zeros, independently of deployment values', () => {
  const { careerCard, reportCard } = share();
  const summary = demo.career({ accountId: 202 });
  Object.assign(summary.performance, { kills: 7, losses: 4, pairedDestructionScore: 400, pairedLossScore: 200 });
  assert.equal(careerCard(summary).kd, '1.75');
  for (const [kills, losses, kd] of [[0, 3, '0.00'], [7, 4, '1.75'], [8, 0, '–'], [null, 3, '–']]) {
    assert.equal(reportCard({ ...row, performance: { ...row.performance, kills, losses } }).kd, kd);
  }
});

const detail = {
  name: 'Falcon', steamId: 'PrivateSteam', note: { body: 'Secret' }, id: 789654,
  profile: { rating: 2210, level: 42, ratingGames: 117, rank: 15,
    ranked: { killLossRatio: 1.5, winRate: .63, leaves: 0, averageMinutes: 27, costRatio: 8.01 },
    favoriteSpecs: [{ name: '机械化步兵', games: 4 }] },
  coPlayers: [{ id: 987654, name: 'Winter', games: 11 }, { id: 787654, name: null, games: 8 }],
  matchRatings: [{ at: 1, before: 2204, after: 2210 }], history: [],
};
const fights = [{ mode: 'ranked', team: 'alpha', composition: [{ class: 'tank', count: 1, value: 500 }],
  durationSecs: 2700, performance: { destructionScore: 4800, lossScore: 4000, objectives: 2, spawnedScore: 8100 },
  deployedUnits: [{ id: 1, name: 'Abrams' }], modelValues: {1: 840}, opening: [{ id: 2, name: 'Ranger' }] }];

test('profile and each opt-in list use archive data, without implicit nicknames, notes or IDs', () => {
  const { playerCard, playerExtras, customizeCard, reportCard } = share();
  const base = playerCard(detail, fights);
  assert.deepEqual(base.metrics.map(m => m.value), ['2210', '42', '15', '117', '63%', '1.50', '0', '27 分钟']);
  assert.deepEqual(base.radar.combat, [4800, 2, 4000, 180]);
  assert.deepEqual(base.trend, [2204, 2210]);
  const extra = playerExtras(detail, fights);
  const plain = JSON.stringify(customizeCard(base, extra, []));
  assert.doesNotMatch(plain, /Secret|Steam|789654|Falcon|Winter|Abrams|Ranger|资料时间|价值比|损毁比|8\.01/);
  const full = JSON.stringify(customizeCard(base, extra, ['name', 'units', 'opening', 'peers', 'specs']));
  for (const s of ['Falcon','Winter','Abrams','840','Ranger','100%','机械化步兵','K/D']) assert.ok(full.includes(s), s);
  assert.doesNotMatch(full, /Secret|Steam|789654|987654|787654|8\.01/);
  const onlyOpening = JSON.stringify(customizeCard(reportCard(row), extra, ['opening']));
  assert.match(onlyOpening, /Ranger/);
  assert.doesNotMatch(onlyOpening, /Abrams|Winter|Falcon|overview/);
  assert.equal(playerCard({ ...detail, profile: null }, []).metrics[0].value, '–');
  assert.ok(playerCard(detail, []).radar.preferences.every(x => x == null));
});

test('individual report follows the selected side and stats even without a local account or ranking', () => {
  const { participantCard } = share();
  const p = { ...fights[0], name: 'Private', team: 'bravo', destruction: 11, losses: 5, destructionScore: 1500,
    lossesScore: 1000, objectives: null, sorties: 1, spawnedScore: 3800, oldRating: 2100, newRating: 2087 };
  const view = { analysis: { winner: 'alpha', startTime: 1, durationSecs: 1350 }, mode: 'ranked', isDraw: false };
  const card = participantCard(p, view, 'Secret');
  assert.deepEqual([card.result, card.kd, card.delta, card.metrics[4].value], ['失败', '2.20', -13, '0']);
  assert.deepEqual(card.radar.combat, [3000, 0, 2000, 3800 * 60 / 1350]);
  assert.doesNotMatch(JSON.stringify(card), /Secret|Private/);
  const custom = participantCard(p, { ...view, mode: 'custom', isDraw: true }, null);
  assert.deepEqual([custom.result, custom.before, custom.after, custom.delta], ['平局', null, null, null]);
});

test('posters grow for included lists; long multilingual text stays in separate measured slots', () => {
  const { playerCard, playerExtras, customizeCard, drawCard } = share();
  const data = { ...detail, name: '测试🪂'.repeat(120), coPlayers: [{ name: 'W'.repeat(200), games: 50 }] };
  const extra = playerExtras(data, fights);
  const base = playerCard(data, fights);
  function render(card) {
    const bounds = [];
    const ctx = new Proxy({
      measureText: text => ({ width: [...text].length * parseFloat(ctx.font.split(' ')[1]) }),
      fillText(text, x, y) {
        const w = this.measureText(text).width;
        const l = x - (this.textAlign === 'right' ? w : this.textAlign === 'center' ? w / 2 : 0);
        assert.ok(l >= 0 && l + w <= canvas.width && y >= 0 && y < canvas.height, text);
        assert.ok(!bounds.some(b => b.y === y && l < b.r && b.l < l + w), text);
        bounds.push({ l, r: l + w, y, text });
      },
      createLinearGradient: () => ({ addColorStop() {} }),
    }, { get: (o, k) => o[k] ?? (() => {}) });
    const canvas = { getContext: () => ctx };
    drawCard(canvas, card);
    return { height: canvas.height, text: bounds.map(b => b.text).join(' ') };
  }
  const full = render(customizeCard(base, extra, ['name','units','opening','peers','specs']));
  assert.ok(full.height > render(base).height);
  assert.match(full.text, /…/);
  assert.match(full.text, /分\/45分钟/);
  const missing = render({ ...share().reportCard(row), before: null, after: null, delta: null });
  assert.match(missing.text, /本场没有 ELO 变化数据/);
  assert.doesNotMatch(full.text, /价值比|损毁比|资料时间|undefined|NaN|Infinity/);
});

test('a custom owner report can use its scoreboard row when there is no ranked performance sample', () => {
  const { reportCard } = share();
  const custom = { ...row, mode: 'custom', performance: null, ratingBefore: null, ratingAfter: null, ratingDelta: null };
  const player = { id: custom.selfId, team: 'bravo', destruction: 15, losses: 4, objectives: null, sorties: 2 };
  const card = reportCard(custom, player);
  assert.equal(card.kd, '3.75');
  assert.equal(card.metrics[4].value, '0');
  assert.equal(reportCard(custom, { ...player, id: 9981 }).kd, '–');
  assert.equal(reportCard(custom, { ...player, team: 'alpha' }).kd, '–');
});
