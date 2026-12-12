import test from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { h } from 'vue';
import { renderToString } from 'vue/server-renderer';
import { createServer } from 'vite';
import vue from '@vitejs/plugin-vue';

const read = name => readFile(new URL(name, import.meta.url), 'utf8').then(JSON.parse);
const icons = await read('../src/overlay/forecast-loadouts.json');
const archive = await read('../src/dev/air-forecast.json');

test('actual aircraft options preserve distinct bomb variants and quantities', async () => {
  const catalog = await read('../src-tauri/src/air/forecast-catalog.json');
  for (const [plane, option, name, count] of [
    ['Su-57', 1106, 'PBK-500U', 2], ['Su-34', 1143, 'RBK-500', 4],
    ['Su-34', 1141, 'FAB-500ShL', 4], ['Su-24M2', 1174, 'FAB-250ShL', 4],
    ['F-15E Strike Eagle', 2060, 'Mk82 Snakeye', 8],
  ]) {
    const p = Object.values(catalog).find(p => p.name === plane);
    const turrets = p.slots.find(s => option in s.choices).choices[option];
    const bombs = turrets.flatMap(t => p.mounts[t]?.[2] ?? []).filter(([role]) => role === 8);
    assert.deepEqual([...new Set(bombs.map(([, label]) => label))], [name], plane);
    assert.equal(bombs.reduce((sum, [, , qty]) => sum + qty, 0), count);
  }
});

test('the HUD atlas covers every forecast weapon and identifies each ARM by name', async () => {
  const catalog = await read('../src-tauri/src/air/forecast-catalog.json');
  for (const plane of Object.values(catalog))
    for (const [, , kit] of Object.values(plane.mounts))
      for (const [flag, name] of kit) assert.equal(icons[name]?.[1], flag, name);
  const image = await readFile(new URL('../public/ui-icons/air/forecast-loadouts.png', import.meta.url));
  assert.equal(image.readUInt32BE(16), 84);
  assert.equal(image.readUInt32BE(20), 36 * Object.keys(icons).length);
  assert.equal(new Set(Object.values(icons).map(([slot]) => slot)).size, Object.keys(icons).length);
});

test('forecast rows show two named stores, orange only on ARM, and overflow by distinct types', async () => {
  const server = await createServer({ configFile: false, plugins: [vue()], appType: 'custom',
    server: { middlewareMode: true, watch: null, hmr: false, ws: false },
    optimizeDeps: { noDiscovery: true, include: [] }, logLevel: 'error' });
  try {
    const { default: Forecast } = await server.ssrLoadModule('/src/overlay/AirForecast.vue');
    const heli = { ...archive.opening[0], unitId: 46, name: 'Ka-52 Alligator', role: 16,
      weapons: ['4× Verba', '2× Vikhr', '1× test gun'] };
    const sample = { ...archive, openingHelicopters: [heli] };
    const deployment = await renderToString(h(Forecast, { post: false, forecast: sample }));
    assert.match(deployment, /首波直升机/);
    assert.match(deployment, /Ka-52 Alligator/);
    assert.match(deployment, /4× Verba/);
    // Roles drive ordering only; keep the catalog name and the observed price in the row.
    assert.doesNotMatch(deployment, /对空武直|可运兵|其他直升机|鱼鹰/);
    const o = { ...heli, unitId: 259, name: 'CV-22B Osprey', role: 32, cost: 225 };
    const osprey = await renderToString(h(Forecast, { post: false, forecast: { ...sample, openingHelicopters: [o] } }));
    assert.match(osprey, /CV-22B Osprey/);
    assert.match(osprey, /225 分/);
    assert.doesNotMatch(osprey, /鱼鹰/);
    const post = await renderToString(h(Forecast, { post: true, forecast: sample, matchKey: 'example' }));
    assert.match(post, /后续战机/);
    assert.match(post, /回看首波/);
    assert.doesNotMatch(post, /调整分队|收起分队/);
    assert.match(deployment, /F-22/);
    assert.doesNotMatch(await renderToString(h(Forecast, { post: true, forecast: sample })), /首波直升机|Ka-52 Alligator/);
    const su = { ...archive.later.find(r => r.name === 'Su-34'), cost: 435,
      weapons: ['2× Kh-31P', '6× ODAB-500', '2× R-73', '2× R-77-1', '1× GSh-30-1'] };
    const render = weapons => renderToString(h(Forecast, { post: true,
      forecast: { ...archive, later: [{ ...su, weapons }] } }));
    const row = await render(su.weapons);
    const merged = await render(['2× Kh-58UShK', '2× R-73', '2× Kh-58UShK']);
    assert.match(merged, /4× Kh-58UShK/);
    assert.doesNotMatch(merged, /2× Kh-58UShK|class="extra air-action"/);
    const { default: Kit } = await server.ssrLoadModule('/src/main/PreferenceLoadouts.vue');
    const kit = await renderToString(h(Kit, { ground: false, options: [
      '中间挂架 · 2x Kh-58UShK反辐射导弹', '内侧挂架 · 2x Kh-58UShK反辐射导弹',
    ] }));
    assert.match(kit, /4×</);
    assert.doesNotMatch(kit, /class="[^"]*\barm\b/);
    const variants = await renderToString(h(Forecast, { post: true, forecast: { ...archive, later: [
      { ...su, percent: 40, weapons: ['2× Kh-31P', '2× R-73', '1× GSh-30-1'] },
      { ...su, percent: 15, weapons: ['2× Kh-31P', '2× R-77-1', '1× GSh-30-1'] },
    ] } }));
    assert.match(variants, /2× R-73[^]*?≈40%[^]*?2× R-77-1[^]*?≈15%/);
    assert.equal((variants.match(/2× R-73</g) ?? []).length, 1);
    assert.match(row, /class="(?:arm weapon|weapon arm)"[^]*?2× Kh-31P/);
    assert.match(row, /class="weapon"[^]*?6× ODAB-500/);
    assert.match(row, /<button[^>]*class="extra air-action"[^>]*aria-expanded="false"[^>]*>\+3</);
    assert.match(row, new RegExp(`class="silhouette"[^>]*mask-position:0 ${-12 * icons['Kh-31P'][0]}px`));
    assert.match(row, new RegExp(`class="(?:flip silhouette|silhouette flip)"[^>]*mask-position:0 ${-12 * icons['ODAB-500'][0]}px`));
    assert.match(row, /435 分/);
    assert.doesNotMatch(row, /反辐射|对地/);
    for (const name of ['Kh-31P', 'ODAB-500'])
      assert.ok(row.includes(`mask-position:0 ${-12 * icons[name][0]}px`), name);
    const multi = await render(['2× AGM-88 HARM', '2× JSOW 1000lb', '4× AIM-174', '2× Mk84 2000lb']);
    assert.equal((multi.match(/class="weapon-name"/g) ?? []).length, 2);
    assert.match(multi, /4× AIM-174/);
    assert.match(multi, /class="extra air-action"[^>]*>\+2</);
    const aa = await render(['1× M61 20mm', '2× AIM-9', '1× ODAB-500']);
    assert.match(aa, /ODAB-500[^]*2× AIM-9/);
    assert.doesNotMatch(aa, /M61 20mm|空空/);
    assert.doesNotMatch(await render(['1× M61 20mm', '2× AIM-9']), /class="extra air-action"/);
    assert.doesNotMatch(await render(['1× Uncatalogued']), /class="silhouette|class="extra air-action"/);
    assert.match(await render([]), /class="unspecified"/);
  } finally { await server.close(); }
});
