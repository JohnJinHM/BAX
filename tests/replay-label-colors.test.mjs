import test from 'node:test';
import assert from 'node:assert/strict';
import { loadTs } from './load-ts.mjs';

const { parseReplayLabelCode } = loadTs('../src/replay/label-colors.ts');
const { assignPlayerStyles, briefingTheme } = loadTs('../src/replay/theme.ts');
const code = 'Zv8A3NzcUP+WALaSYuD/AEu9rjsC/11dugBK/1neiwCt';
const expected = {
  self: '#66FF00',
  transferred: '#DCDCDC',
  allies: ['#50FF96', '#00B692', '#62E0FF', '#004BBD'],
  enemies: ['#AE3B02', '#FF5D5D', '#BA004A', '#FF59DE', '#8B00AD'],
};

test('decodes a game code to the same 11 RGB values as the registry settings', () => {
  assert.deepEqual(parseReplayLabelCode(`  ${code}\n`), expected);
  assert.equal(parseReplayLabelCode(''), null);
  assert.equal(parseReplayLabelCode(null), null);
  assert.equal(parseReplayLabelCode(code.slice(1)), null);
  assert.equal(parseReplayLabelCode(code + 'AAAA'), null);
  assert.equal(parseReplayLabelCode(code.replace('+', '!')), null);
  assert.equal(parseReplayLabelCode(code.replace('+', '=')), null);
});

test('assigns the colors from the full roster and follows the observer across teams', () => {
  const players = Array.from({ length: 10 }, (_, i) => ({ id: i + 1, team: i < 5 ? 'alpha' : 'bravo' })).reverse();
  const theme = { ...briefingTheme, players: { ...briefingTheme.players, ...parseReplayLabelCode(code) } };
  const alpha = assignPlayerStyles(theme, players, 3);
  assert.deepEqual([3, 1, 2, 4, 5, 6, 7, 8, 9, 10].map(id => alpha.get(id).color),
    [expected.self, ...expected.allies, ...expected.enemies]);
  assert.deepEqual(assignPlayerStyles(theme, [...players].reverse(), 3), alpha);
  const bravo = assignPlayerStyles(theme, players, 9);
  assert.deepEqual([9, 6, 7, 8, 10, 1, 2, 3, 4, 5].map(id => bravo.get(id).color),
    [expected.self, ...expected.allies, ...expected.enemies]);
  assert.equal(bravo.get(3).role, 'enemy');
  assert.deepEqual(theme.objective, briefingTheme.objective);
});
