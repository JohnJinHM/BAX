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

test('status messages follow the language even after a sync finishes', () => {
  const { syncText, logImportText, nativeText } = loadTs('../src/i18n/feedback.ts');
  const result = { stopped: false, saved: 1, reused: 2, skipped: 1, failure: '战报名单与玩家不符' };
  const status = computed(() => syncText(result));
  assert.match(status.value, /已有 2 场 · 本次收录 1 场/);
  setLocale('en');
  assert.match(status.value, /2 already saved · 1 added · 1 skipped/);
  assert.doesNotMatch(status.value, /\p{Script=Han}/u);
  assert.match(syncText({ ...result, stopped: true, failure: null }), /Stopped/);
  assert.equal(logImportText({ files: 1, matches: 2, failed: 0 }), 'Read 1 log and recorded 2 matches');
  assert.equal(logImportText({ files: 2, matches: 1, failed: 1 }), 'Read 2 logs and recorded 1 match, 1 failed');
  assert.equal(nativeText('无法读取所选目录：D:/中文/Logs'), 'Could not read the selected folder: D:/中文/Logs');
  assert.equal(nativeText('检查更新失败: timeout'), 'Update check failed: timeout');
  assert.equal(nativeText('Unknown system message'), 'Unknown system message');
  setLocale('zh-CN');
  assert.match(status.value, /查询完成/);
});

test('separate labels for states, actions, counts and maps', () => {
  const { unitClassCaption, mapLabel } = loadTs('../src/shared/format.ts');
  setLocale('en');
  assert.equal(tr('关闭'), 'Close');
  assert.equal(tr('停用'), 'Off');
  assert.equal(tr('离场'), 'Early exits');
  assert.equal(tr('提前离场'), 'Left early');
  assert.equal(tr('{0} 套挂载', 1), '1 loadout');
  assert.equal(tr('另有 {0} 套挂载', 1), '1 more loadout');
  assert.equal(unitClassCaption('airDefense', 48), 'AD');
  assert.equal(unitClassCaption('airDefense', 180), 'Air defense');
  assert.equal(mapLabel('伊格纳利纳核电站'), 'Ignalina Powerplant');
  assert.equal(mapLabel('地图自定义'), '地图自定义');
  setLocale('zh-CN');
  assert.equal(unitClassCaption('airDefense', 48), '防空');
  assert.equal(unitClassCaption('ifv', 45), '步战类');
  assert.equal(mapLabel('伊格纳利纳核电站'), '伊格纳利纳核电站');
});

test('hotkey and native errors keep details while switching languages', () => {
  const { hotkeyText, nativeText } = loadTs('../src/i18n/feedback.ts');
  const error = { action: 'toggleLock', shortcut: 'Ctrl+F8', reason: { kind: 'duplicate' } };
  const message = computed(() => hotkeyText(error));
  assert.match(message.value, /重复/);
  setLocale('en');
  assert.match(message.value, /Ctrl\+F8.*assigned/);
  assert.equal(nativeText('网络错误：无法连接数据源（permission denied）'), 'Network error: Could not connect to the data source (permission denied)');
  assert.equal(nativeText('无法写入诊断日志目录 D:/日志：busy'), 'Could not write diagnostic logs to D:/日志: busy');
});
