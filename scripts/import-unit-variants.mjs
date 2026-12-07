import { readFile, writeFile, copyFile } from 'node:fs/promises';
import path from 'node:path';

const args = process.argv.slice(2);
const [root = 'C:/Projects/BA-Units/output', assets = 'C:/Projects/BA-DeckEditor/public/assets/thumbnails'] =
  args.filter(arg => arg !== '--labels-only');
const read = async (file) => JSON.parse(await readFile(path.join(root, file), 'utf8'));
const mods = new Map((await read('tables/Modifications.json')).map(m => [m.Id, m]));
const loc = new Map(Object.entries(await read('localization/eng.json')).map(([k, v]) => [k.toLowerCase(), v]));
const chinese = new Map(Object.entries(await read('localization/chi.json')).map(([k, v]) => [k.toLowerCase(), v]));
const caption = key => key ? (chinese.get(key.toLowerCase()) || label(key)) : null;
const label = key => key ? (loc.get(key.toLowerCase()) ?? key) : null;
// Archives carry the Chinese caption, not the original localization key. These
// five captions each refer to multiple English spellings in the shipped data.
const sharedCaptions = new Map([
  ['弹药 · 高爆弹头', 'Ammunition · High explosive warhead'],
  ['弹药 · 集束弹头', 'Ammunition · Cluster warhead'],
  ['弹药 · ATACMS弹道导弹, 集束弹头', 'Ammunition · ATACMS cluster missile'],
  ['装甲组件 · 附加装甲', 'Armor package · Additional armor'],
  ['外侧挂架 · 电子对抗吊舱', 'Outer pylons · ECM pod'],
]);
const translations = new Map();
const options = (await read('tables/Options.json')).map(o => {
  const mod = mods.get(o.ModificationId);
  if (!mod) throw new Error(`Missing modification ${o.ModificationId}`);
  const keys = [mod.UIName, o.UIName];
  const config = keys.map(caption).filter(Boolean).join(' · ');
  const english = sharedCaptions.get(config) ?? keys.map(label).filter(Boolean).join(' · ');
  if (translations.has(config) && translations.get(config) !== english)
    throw new Error(`Ambiguous archived loadout caption: ${config}`);
  translations.set(config, english);
  return { id: o.Id, unit: mod.UnitId, mod: mod.Id, order: mod.Order,
    config,
    replace: o.ReplaceUnitId, name: label(o.ReplaceUnitName), suffix: label(o.ConcatenateWithUnitName), thumbnail: o.ThumbnailOverride };
});
await writeFile('src/i18n/loadouts-en.json', JSON.stringify(Object.fromEntries(
  [...translations].filter(([zh, en]) => zh !== en).sort(([a], [b]) => a < b ? -1 : a > b ? 1 : 0)
), null, 2) + '\n');
if (args.includes('--labels-only')) process.exit(0);
const units = await read('tables/Units.json');
const files = new Set([...units.map(u => u.ThumbnailFileName), ...options.map(o => o.thumbnail)].filter(Boolean));
const available = new Set();
for (const file of files) {
  if (/[\\/]/.test(file)) continue;
  try {
    await copyFile(path.join(assets, `${file}.webp`), `public/unit-icons/${file}.webp`);
    available.add(file);
  } catch (e) { if (e.code !== 'ENOENT') throw e; }
}
const thumbnail = file => available.has(file) ? `${file}.webp` : null;
const data = {
  version: (await read('manifest.json')).game_version,
  units: units.map(u => ({ id: u.Id, name: u.HUDName || u.Name, thumbnail: thumbnail(u.ThumbnailFileName) })),
  options: options.map(o => ({ ...o, thumbnail: thumbnail(o.thumbnail) })),
};
await writeFile('crates/bax-engine/src/unit-variants.json', JSON.stringify(data) + '\n');
console.log(`Imported ${data.units.length} units and ${data.options.length} options (${data.version}).`);
