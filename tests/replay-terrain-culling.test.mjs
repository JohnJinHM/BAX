import assert from 'node:assert/strict';
import test, { after } from 'node:test';
import * as THREE from 'three';
import { createServer } from 'vite';

const vite = await createServer({ configFile: false, optimizeDeps: { noDiscovery: true },
  server: { middlewareMode: true, hmr: false, ws: false, watch: null }, appType: 'custom' });
after(() => vite.close());
const { heightfieldTerrain } = await vite.ssrLoadModule('/src/replay/terrain.ts');
const { perspectiveClipPlanes, ReplayStage } = await vite.ssrLoadModule('/src/replay/stage.ts');
const { briefingTheme } = await vite.ssrLoadModule('/src/replay/theme.ts');

test('heightfieldTerrain culls off-map building instances and skips completely out-of-bounds templates', () => {
  const bounds = { xmin: 0, xmax: 1000, zmin: -1000, zmax: 0 };
  const light = {
    uSun: { value: new THREE.Vector3(1, 2, 1).normalize() },
    uAmbient: { value: 0.5 },
    uFogColor: { value: new THREE.Color('#09111b') },
    uFogNear: { value: 1000 },
    uFogFar: { value: 10000 },
  };
  const map = new THREE.DataTexture(new Uint8Array(16), 2, 2);
  const boxA = new THREE.BoxGeometry(20, 12, 20);
  const boxB = new THREE.BoxGeometry(10, 10, 10);
  const at = (x, z) => new THREE.Matrix4().makeTranslation(x, 100, z);
  const rotated = at(450, 17).multiply(new THREE.Matrix4().makeRotationY(Math.PI / 4)).scale(new THREE.Vector3(2, 1, 1));
  const terrain = heightfieldTerrain(light, briefingTheme, {
    bounds,
    segments: 8,
    heightAt: () => 100,
    map,
    templates: [
      // 含完全出界、跨界、压线和旋转放大的实例。
      { geometry: boxA, matrices: [at(-250, -300), at(200, -300), at(1006, -700), at(-10, -500), rotated, at(1250, -700)], enterable: true },
      // 全部在地图外的模板：整个 InstancedMesh 批次跳过
      { geometry: boxB, matrices: [at(-400, -500), at(1500, 200)], enterable: true },
    ],
  });
  assert.equal(terrain.buildings, 4);
  assert.ok(terrain.buildingAt(999, 100, -700) >= 0, 'crossing footprint remains garrisonable');
  assert.ok(terrain.buildingAt(0, 100, -500) >= 0, 'touching edge is retained');
  const instanced = [];
  terrain.root.traverse(obj => { if (obj instanceof THREE.InstancedMesh) instanced.push(obj); });
  assert.equal(instanced.length, 1, 'all-off-map template should not create a draw call');
  assert.equal(instanced[0].count, 4);
  const m = new THREE.Matrix4();
  instanced[0].getMatrixAt(1, m);
  assert.equal(m.elements[12], 1006, 'instance indices remain compact after culling');
  terrain.dispose();
  boxA.dispose();
  boxB.dispose();
});

test('perspectiveClipPlanes tightens near plane proportionally while keeping safe far range', () => {
  const close = perspectiveClipPlanes(150);
  assert.equal(close.near, 2);
  assert.ok(close.far >= 60000);

  const mid = perspectiveClipPlanes(2000);
  assert.equal(mid.near, 20);
  assert.ok(mid.far >= 60000);

  const wide = perspectiveClipPlanes(15000);
  assert.equal(wide.near, 80);
  assert.equal(wide.far, 15000 * 6 + 40000);
});

test('perspective labels in front of the near plane or behind the camera remain hidden', () => {
  const camera = new THREE.PerspectiveCamera(42, 1, 2, 60000);
  const project = z => ReplayStage.prototype.toScreen.call({ camera, width: 100, height: 80 }, new THREE.Vector3(0, 0, z));
  assert.equal(project(5), null);
  assert.equal(project(0), null);
  assert.equal(project(-1), null);
  assert.deepEqual(project(-3), { x: 50, y: 40 });
});
