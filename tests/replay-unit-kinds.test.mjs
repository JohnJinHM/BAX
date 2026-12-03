import test from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import ts from 'typescript';

// unit-kinds.ts 只有类型导入，编译后可以直接从 data URL 导入
const source = await readFile(new URL('../src/replay/unit-kinds.ts', import.meta.url), 'utf8');
const code = ts.transpileModule(source, { compilerOptions: { module: ts.ModuleKind.ESNext, target: ts.ScriptTarget.ES2022 } }).outputText;
const { modelKindOf, isAirborneType, maxSpeedOf, UnitType } = await import(`data:text/javascript;base64,${Buffer.from(code).toString('base64')}`);

const { Foot, Vehicle, Rotary, FixedWing, Ship } = UnitType;

test('foot units use the infantry figures, with a separate recon team', () => {
  assert.equal(modelKindOf('infantry', Foot, 30), 'infantry');
  assert.equal(modelKindOf('recon', Foot, 32), 'reconFoot');
  // 飞行员、车组属于“其他”类，但仍是徒步
  assert.equal(modelKindOf('other', Foot, 0), 'infantry');
});

test('recon vehicles split by role into tank, IFV and light vehicle variants', () => {
  assert.equal(modelKindOf('recon', Vehicle, 11), 'reconTank');
  assert.equal(modelKindOf('recon', Vehicle, 10), 'reconIfv');
  assert.equal(modelKindOf('recon', Vehicle, 13), 'recon');
  assert.equal(modelKindOf('recon', Vehicle, 12), 'recon');
  assert.equal(modelKindOf('recon', Vehicle, -1), 'recon');
});

test('recon aircraft are drones, not ground recon vehicles', () => {
  assert.equal(modelKindOf('recon', FixedWing, 100), 'drone');
  assert.equal(modelKindOf('recon', Rotary, 70), 'rotorDrone');
  assert.equal(modelKindOf('jet', FixedWing, 100), 'drone');
  assert.equal(modelKindOf('jet', FixedWing, 164), 'jet');
  assert.equal(modelKindOf('helicopter', Rotary, 73), 'helicopter');
  // 气象气球：“其他”类的固定翼无人机角色，保留通用标记
  assert.equal(modelKindOf('other', FixedWing, 100), 'other');
});

test('other-category vehicles borrow the closest vehicle shape by role', () => {
  assert.equal(modelKindOf('other', Vehicle, 11), 'tank');
  assert.equal(modelKindOf('other', Vehicle, 10), 'ifv');
  assert.equal(modelKindOf('other', Vehicle, 14), 'transport');
  assert.equal(modelKindOf('other', Vehicle, 0), 'other');
  assert.equal(modelKindOf('other', Ship, 0), 'other');
});

test('ordinary classes pass through unchanged', () => {
  for (const kind of ['tank', 'ifv', 'transport', 'supply', 'artillery', 'airDefense']) {
    assert.equal(modelKindOf(kind, Vehicle, 0), kind);
  }
});

test('only rotary and fixed-wing types fly', () => {
  assert.equal(isAirborneType(Rotary), true);
  assert.equal(isAirborneType(FixedWing), true);
  for (const type of [Foot, Vehicle, Ship]) assert.equal(isAirborneType(type), false);
});

test('teleport speed limits rise from foot to fixed-wing', () => {
  assert.ok(maxSpeedOf(Foot) < maxSpeedOf(Vehicle));
  assert.ok(maxSpeedOf(Vehicle) < maxSpeedOf(Rotary));
  assert.ok(maxSpeedOf(Rotary) < maxSpeedOf(FixedWing));
  // 直升机每秒七八十米、固定翼每秒数百米都算正常移动
  assert.ok(maxSpeedOf(Rotary) > 80);
  assert.ok(maxSpeedOf(FixedWing) > 400);
  assert.equal(maxSpeedOf(Ship), maxSpeedOf(Vehicle));
});
