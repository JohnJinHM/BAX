import assert from 'node:assert/strict';
import test, { after } from 'node:test';
import { createServer } from 'vite';

const vite = await createServer({ configFile: false, optimizeDeps: { noDiscovery: true },
  server: { middlewareMode: true, hmr: false, ws: false, watch: null }, appType: 'custom' });
after(() => vite.close());
const { isRadarActiveAt, prepareScene, radarLabelAt, radarStatusAt } = await vite.ssrLoadModule('/src/replay/scene.ts');

const baseFile = {
  format: 1,
  match: 9000002,
  client: '1.3.0.1',
  map: null,
  mapName: 'Testland',
  duration: 120,
  winner: null,
  players: [],
  missiles: [],
  shots: [],
  ammo: {},
  deaths: [],
  control: [],
};

test('prepareScene preserves live radar tracks and derives hasRadarTelemetry', () => {
  const scene = prepareScene({
    ...baseFile,
    hasRadarTelemetry: true,
    units: [
      {
        id: 20, player: 11, unit: 12, kind: 'airDefense', name: 'Pantsir S1',
        born: 10, end: null, death: null, track: [10, 0, 0, 0],
        radar: [20.5, 1, 30.5, 0, 35.5, 1],
      },
      {
        id: 21, player: 11, unit: 31, kind: 'airDefense', name: 'Tor',
        born: 10, end: null, death: null, track: [10, 10, 0, 0],
      },
    ],
  });
  assert.equal(scene.hasRadarTelemetry, true);
  assert.deepEqual(scene.units[0].radar, [20.5, 1, 30.5, 0, 35.5, 1]);
  assert.equal(scene.units[1].radar, undefined);

  // 未显式写 hasRadarTelemetry 但存在单元 radar 轨迹时自动推导为 true
  const inferred = prepareScene({
    ...baseFile,
    units: [{
      id: 20, player: 11, unit: 12, kind: 'airDefense', name: 'Pantsir S1',
      born: 10, end: null, death: null, track: [10, 0, 0, 0],
      radar: [20.5, 1],
    }],
  });
  assert.equal(inferred.hasRadarTelemetry, true);

  // 旧场景既无标志也无轨迹时为 false
  const legacy = prepareScene({ ...baseFile, units: [] });
  assert.equal(legacy.hasRadarTelemetry, false);
});

test('only an observed switch establishes radar state, including after seeking back', () => {
  const sam = { unit: 12, born: 10, end: 60, death: 45, radar: [20.5, 1, 30.5, 0, 35.5, 1] };
  assert.equal(radarLabelAt(sam, 20.5), '雷达开启');
  assert.equal(radarLabelAt(sam, 35), '雷达关闭');
  assert.equal(radarLabelAt(sam, 35.5), '雷达开启');
  assert.equal(radarLabelAt(sam, 15), '雷达未知');
  assert.equal(isRadarActiveAt(sam, 15), undefined);
  assert.equal(isRadarActiveAt(sam, 30.5), false);
  assert.equal(radarLabelAt(sam, 9), null);
  assert.equal(radarLabelAt(sam, 45), null);
  assert.equal(radarLabelAt({ ...sam, death: null }, 60), null);
});

test('missing telemetry is per unit and radarless equipment has no readout', () => {
  const sam = { unit: 31 };
  assert.equal(radarStatusAt(sam, 50), 'unknown');
  assert.equal(isRadarActiveAt(sam, 50), undefined);
  assert.equal(radarStatusAt({ unit: 3 }, 50), 'none');
  assert.equal(radarStatusAt({ unit: 221, options: [518] }, 50), 'none');
  assert.equal(radarStatusAt({ unit: 221, options: [519] }, 50), 'unknown');
  assert.equal(prepareScene({ ...baseFile, units: [], hasRadarTelemetry: true }).hasRadarTelemetry, false);
});
