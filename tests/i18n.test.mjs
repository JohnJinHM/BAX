import test, { afterEach } from 'node:test';
import assert from 'node:assert/strict';
import { loadTs } from './load-ts.mjs';

const { getLocale, resolveLocale, setLocale, t } = loadTs('../src/i18n/index.ts');
const { initLanguage } = loadTs('../src/i18n/desktop.ts');
const { tr, specializationName } = loadTs('../src/i18n/vue.ts');
const { badgeSymbol, placement } = loadTs('../src/shared/player-display.ts');
const { computed } = loadTs('vue');

afterEach(() => setLocale('zh-CN'));

test('desktop windows start in Simplified Chinese during translation review', () => {
  setLocale('en');
  initLanguage();
  assert.equal(getLocale(), 'zh-CN');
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
