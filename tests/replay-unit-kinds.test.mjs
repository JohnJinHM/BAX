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
  assert.equal(modelKindOf('helicopter', Rotary, 71), 'helicopter');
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

test('artillery, air defense, anti-tank, helicopters and bombers split by role', () => {
  // 火炮：火箭炮、迫击炮；自行榴弹炮与战术导弹车仍是火炮
  assert.equal(modelKindOf('artillery', Vehicle, 130), 'mlrs');
  assert.equal(modelKindOf('artillery', Vehicle, 131), 'mortar');
  assert.equal(modelKindOf('artillery', Vehicle, 132), 'artillery');
  assert.equal(modelKindOf('artillery', Vehicle, 133), 'artillery');
  // 防空：近程一个新模型，远程沿用原来的防空模型
  assert.equal(modelKindOf('airDefense', Vehicle, 16), 'shorad');
  assert.equal(modelKindOf('airDefense', Vehicle, 15), 'airDefense');
  // 步战类里的反坦克车
  assert.equal(modelKindOf('ifv', Vehicle, 13), 'atgmCarrier');
  assert.equal(modelKindOf('ifv', Vehicle, 10), 'ifv');
  // 武装直升机与侦察直升机；通用、运输直升机不变
  assert.equal(modelKindOf('helicopter', Rotary, 73), 'attackHeli');
  assert.equal(modelKindOf('helicopter', Rotary, 70), 'attackHeli');
  assert.equal(modelKindOf('helicopter', Rotary, 72), 'helicopter');
  // 轰炸机；运输机、攻击机仍是固定翼
  assert.equal(modelKindOf('jet', FixedWing, 162), 'bomber');
  assert.equal(modelKindOf('jet', FixedWing, 163), 'jet');
  assert.equal(modelKindOf('jet', FixedWing, 160), 'jet');
  // 旧场景没有 Role 时按兵种
  assert.equal(modelKindOf('artillery', Vehicle, -1), 'artillery');
  assert.equal(modelKindOf('helicopter', Rotary, -1), 'helicopter');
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
