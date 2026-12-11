import test, { afterEach } from 'node:test';
import assert from 'node:assert/strict';
import { loadTs } from './load-ts.mjs';

const { resolveLocale, setLocale, t } = loadTs('../src/i18n/index.ts');
const { tr, compactLabel, specializationName } = loadTs('../src/i18n/vue.ts');
const { loadoutCaption, unitName } = loadTs('../src/main/unit-labels.ts');
const { combatAxes, preferenceAxes } = loadTs('../src/shared/player-analysis.ts');
const { badgeSymbol, placement } = loadTs('../src/shared/player-display.ts');
const { computed } = loadTs('vue');

afterEach(() => setLocale('zh-CN'));

test('archived unit loadouts and unnamed models follow the active language', () => {
  const catalog = loadTs('../crates/bax-core/src/unit-catalog/1.2.2.1.json');
  const caption = catalog.options[347][7];
  const captions = Object.values(catalog.options).map(option => option[7]);
  const reading = computed(() => [loadoutCaption(caption), unitName('单位 #900010')]);
  assert.deepEqual(reading.value, [caption, '单位 #900010']);
  setLocale('en');
  assert.deepEqual(reading.value, ['Outer pylons · 8x Hellfire-L F&F missiles', 'Unit #900010']);
  for (const config of captions) assert.doesNotMatch(loadoutCaption(config), /\p{Script=Han}/u, config);
  assert.equal(loadoutCaption('Custom · Mk IV'), 'Custom · Mk IV');
  assert.equal(unitName('AH-64D Longbow'), 'AH-64D Longbow');
  setLocale('zh-CN');
  for (const config of captions) assert.equal(loadoutCaption(config), config);
  assert.deepEqual(reading.value, [caption, '单位 #900010']);
});

test('team loadout captions show just the configuration in both languages', () => {
  const caption = '内侧挂架 · 38x 九头蛇火箭弹 (Hydra)';
  assert.equal(loadoutCaption(caption, true), '38x 九头蛇火箭弹 (Hydra)');
  assert.equal(loadoutCaption('Mk IV', true), 'Mk IV');
  setLocale('en');
  assert.equal(loadoutCaption(caption, true), '38x Hydra rockets');
  assert.equal(tr('{0}（我方）', tr('B 队')), 'Team B (Your team)');
});

test('shared links, saved choices and the first supported system language take precedence in order', () => {
  assert.equal(resolveLocale('zh-CN', 'en', ['en-GB']), 'zh-CN');
  assert.equal(resolveLocale('invalid', 'en', ['zh-Hans']), 'en');
  assert.equal(resolveLocale(null, null, ['ja', 'zh-SG', 'en-US']), 'zh-CN');
  assert.equal(resolveLocale(null, null, ['ja']), 'en');
});

test('mounted consumers update without changing user data or persisted badge keys', () => {
  const name = '设置 $& {1}';
  const title = computed(() => tr('{0} 的战报', name));
  assert.equal(title.value, name + ' 的战报');
  setLocale('en');
  assert.equal(title.value, 'Report for ' + name);
  assert.equal(specializationName('美国海军陆战队 + 装甲旅'), 'USMC + Armored Brigade');
  assert.equal(badgeSymbol('挂'), '!');
  assert.equal(placement({ overlay: 'compact', hidden: ['挂'], pages: {} }, 'overlay', '挂'), 'hidden');
  assert.equal(t('{0} 场', 1), '1 match');
  assert.equal(t('{0} 场', 2), '2 matches');
  setLocale('zh-CN');
  assert.equal(title.value, name + ' 的战报');
  assert.equal(badgeSymbol('挂'), '挂');
});

test('English messages retain the same arguments as the source language', () => {
  const plural = { ...loadTs('../src/i18n/replay-en.json'), ...loadTs('../src/i18n/en.json') };
  const singular = loadTs('../src/i18n/en-one.json');
  const slots = text => (text.match(/\{\d+\}/g) ?? []).sort();
  for (const [source, message] of [...Object.entries(plural), ...Object.entries(singular)]) {
    assert.ok(message.trim(), source);
    assert.deepEqual(slots(message), slots(source), source);
  }
  for (const source of Object.keys(singular)) assert.ok(Object.hasOwn(plural, source), source);
});

test('compact HUD captions and radar badges follow a language switch without changing the full labels', () => {
  const jet = preferenceAxes.find(axis => axis.key === 'jet');
  const survival = combatAxes.find(axis => axis.key === 'lossPer45');
  const reading = computed(() => [compactLabel('胜率'), tr('胜率'), jet.label, jet.symbol, survival.label]);
  assert.deepEqual(reading.value, ['胜率', '胜率', '固定翼', '空', '生存']);
  setLocale('en');
  assert.deepEqual(reading.value, ['Odds', 'Win rate', 'Fixed-wing', 'Air', 'Survival']);
  assert.equal(tr('{0} 场在等战报', 1), '1 report pending');
  assert.equal(tr('{0} 场在等战报', 4), '4 reports pending');
  setLocale('zh-CN');
  assert.deepEqual(reading.value, ['胜率', '胜率', '固定翼', '空', '生存']);
});
