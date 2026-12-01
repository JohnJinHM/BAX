import test from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import ts from 'typescript';
const source = await readFile(new URL('../src/shared/roster.ts', import.meta.url), 'utf8');
const compiled = ts.transpileModule(source, { compilerOptions: { module: ts.ModuleKind.ESNext, target: ts.ScriptTarget.ES2022 } }).outputText;
const { archiveBadges, authorPlayerId, currentRelations, playerLabels, rosterGroups } = await import(`data:text/javascript;base64,${Buffer.from(compiled).toString('base64')}`);
const match = { rosterKnown: false, selfTeam: null, players: [] };
test('only confirmed active teammates and opponents receive a relation', () => {
  const active = { rosterKnown: true, selfTeam: 'bravo', phase: 'inBattle', players: [
    { id: 1, team: 'bravo', isSelf: true }, { id: 2, team: 'bravo' },
    { id: 3, team: 'alpha' }, { id: 4, team: 'spectators' },
  ] };
  assert.deepEqual([...currentRelations(active)], [[2, '队友'], [3, '对手']]);
  for (const change of [{ phase: 'ended' }, { rosterKnown: false }, { selfTeam: 'spectators' }, { selfTeam: null }]) {
    assert.equal(currentRelations({ ...active, ...change }).size, 0);
  }
});
test('an anonymous lobby has no inferred players', () => {
  assert.deepEqual(rosterGroups(match), []);
});
test('missing log names never render as IDs', () => {
  const m = { ...match, rosterKnown: true, selfTeam: 'alpha', players: [{ id: 345678, team: 'alpha', name: null, logName: null, profile: null }] };
  let row = rosterGroups(m)[0].players[0];
  assert.equal(row.name,'资料读取中');
  m.players[0].name='Confirmed Raven';
  row = rosterGroups(m)[0].players[0]; assert.equal(row.name,'Confirmed Raven');
  assert.equal(rosterGroups(m).flatMap(g => g.players).length,1);
});
test('archive badges prefer the current player and fall back to cached data', () => {
  const cached = { level: 24, rating: 2100 };
  const profile = { level: 25, rating: 2200 };
  const current = { ...match, players: [{ id: 301, profile, traceCount: 0 }] };
  assert.deepEqual(archiveBadges(301, current, cached, 4), { labels: [], profile, traceCount: 0 });
  assert.deepEqual(archiveBadges(301, match, cached, 4), { labels: [], profile: cached, traceCount: 4 });
});

test('the author badge follows the account in the log roster', () => {
  const other = { symbol: '车', detail: '示例' };
  const author = { symbol: '作', detail: '是作者哟=w=' };
  const labels = { [authorPlayerId]: [other] };
  const players = [
    { id: authorPlayerId, name: 'Renamed', team: 'bravo' },
    { id: 301, name: 'Renamed', isSelf: true, team: 'bravo' },
  ];
  const official = rosterGroups({ ...match, rosterKnown: true, players, labels })[0].players;
  assert.deepEqual(official.map(p => p.labels), [[author, other], []]);
  assert.deepEqual(playerLabels(authorPlayerId, undefined), [author]);
});
