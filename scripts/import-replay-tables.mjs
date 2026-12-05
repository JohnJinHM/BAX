// 回放场景用的精简单位表与弹药表：由 BA-Units 的导出表生成 crates/bax-engine/src/replay-tables.json。
// 单位行：[编号, Type, Role, CategoryType, InfantrySlots, 英文名]；弹药行：[编号, 弹种, TrajectoryType, 速度, 杀伤半径, 英文名]。
// 弹种（导弹、航弹、间瞄、火箭、枪弹、炮弹）在这里按 TrajectoryType、Seeker 和特效预设一次判定好，Rust 与独立查看器直接用。
//   node scripts/import-replay-tables.mjs [BA-Units 的 output 目录] [单位与弹药输出文件] [雷达配置输出文件]
import { readFile, writeFile } from 'node:fs/promises';
import path from 'node:path';

const root = process.argv[2] ?? 'C:/Projects/BA-Units/output';
const out = process.argv[3] ?? 'crates/bax-engine/src/replay-tables.json';
const read = async file => JSON.parse(await readFile(path.join(root, file), 'utf8'));

const BULLET_FX = /BULLET|Sniper|12\.7x99|KPVT|12Gauge/i;
function ammoKind(row) {
  const trajectory = row.TrajectoryType, fx = row.FXPreset ?? '';
  if (trajectory === 110 || trajectory === 200 || row.Seeker) return 'missile';
  if (trajectory >= 400) return 'bomb';
  if (trajectory === 20 || trajectory === 30 || trajectory === 40) return 'indirect';
  if (fx.includes('ROCKET')) return 'rocket';
  if (BULLET_FX.test(fx)) return 'bullet';
  return 'shell';
}
const round = (value, digits = 1) => Math.round(value * 10 ** digits) / 10 ** digits;
const name = row => (row.HUDName || row.Name || '').trim();

const units = (await read('tables/Units.json'))
  .map(u => [u.Id, u.Type ?? 0, u.Role ?? 0, u.CategoryType ?? -1, u.InfantrySlots ?? 0, name(u)])
  .sort((a, b) => a[0] - b[0]);
const ammo = (await read('tables/Ammunitions.json'))
  .map(a => [a.Id, ammoKind(a), a.TrajectoryType, round(a.MaxSpeed || a.MuzzleVelocity || 0), round(a.HealthAOERadius ?? 0), name(a)])
  .sort((a, b) => a[0] - b[0]);
const data = { version: (await read('manifest.json')).game_version, units, ammo };
const text = '{"version":' + JSON.stringify(data.version)
  + ',\n"units":[\n' + units.map(r => JSON.stringify(r)).join(',\n')
  + '\n],\n"ammo":[\n' + ammo.map(r => JSON.stringify(r)).join(',\n') + '\n]}\n';
await writeFile(out, text);
console.log(`Wrote ${units.length} units and ${ammo.length} ammunitions (${data.version}) to ${out}.`);

// 回放查看器也要识别旧场景里的雷达单位。部分型号可选择无雷达配置。
const radarAbilities = new Set((await read('tables/Abilities.json')).filter(a => a.IsRadar).map(a => a.Id));
const radarUnits = (await read('tables/UnitAbilities.json')).filter(a => radarAbilities.has(a.AbilityId)).map(a => a.UnitId);
const options = await read('tables/Options.json');
const withRadar = o => [o.Ability1Id, o.Ability2Id, o.Ability3Id].some(id => radarAbilities.has(id));
const radarSlots = new Set(options.filter(withRadar).map(o => o.ModificationId));
const hardware = {
  units: [...new Set(radarUnits)].sort((a, b) => a - b),
  radarlessOptions: options.filter(o => radarSlots.has(o.ModificationId) && !withRadar(o)).map(o => o.Id).sort((a, b) => a - b),
};
if (!process.argv[3] || process.argv[4]) {
  await writeFile(process.argv[4] ?? 'src/replay/radar-hardware.json', JSON.stringify(hardware) + '\n');
}
