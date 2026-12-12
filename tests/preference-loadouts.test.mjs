import test from 'node:test';
import assert from 'node:assert/strict';
import { loadTs } from './load-ts.mjs';
const { preferenceLoadouts } = loadTs('../src/main/preference-loadouts.ts');

test('preference rows use exact catalog captions and keep unrecognized entries', () => {
  const rows = preferenceLoadouts(['弹舱 · 16x AGM-158 JASSM', '弹舱 · 其他', '内侧挂架 · 2x Kh-31P反辐射导弹']);
  assert.equal(rows[0].name, 'Kh-31P');
  assert.equal(rows[0].flip, false);
  assert.equal(rows[1].flip, true);
  assert.equal(rows[1].name, 'JASSM');
  assert.equal(rows[1].count, 16);
  assert.equal(rows[1].slot, 60);
  assert.equal(rows[2].source, '弹舱 · 其他');
  assert.equal(rows[2].slot, undefined);
  const [ground] = preferenceLoadouts(['武器系统 · 16x 导弹'], true);
  assert.equal(ground.source, '武器系统 · 16x 导弹');
  assert.equal(ground.slot, undefined);
});
