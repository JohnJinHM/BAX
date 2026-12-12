import aircraft from "../../src-tauri/src/air/forecast-catalog.json";
import atlas from "../overlay/forecast-loadouts.json";
import icons from "./preference-icons.json";
import { loadoutCaption } from "./unit-labels";
import { mergeLoadouts, splitQuantity } from "../shared/loadouts";

// Exact game captions → [forecast label, quantity, sprite row, role].
type Entry = readonly (string | number)[];
const catalog: Readonly<Record<string, Entry>> = icons;
const byName = new Map<string, Entry | null>();
const rawItem = (source: string) => splitQuantity(source.replace(/^.*? · /, ""));

// Some mirrored bays only have one slot in the icon catalog. Match the original
// caption before translation, and only reuse an unambiguous label/icon/role.
for (const [source, entry] of Object.entries(catalog)) {
  const { name, count } = rawItem(source);
  if (count == null) continue;
  const previous = byName.get(name);
  if (previous === undefined) byName.set(name, entry);
  else if (previous && (previous[0] !== entry[0] || previous[2] !== entry[2] || previous[3] !== entry[3])) {
    byName.set(name, null);
  }
}

function lookup(source: string) {
  if (Object.hasOwn(catalog, source)) return catalog[source];
  const { name, count } = rawItem(source);
  const alias = count == null ? null : byName.get(name);
  if (alias) return [alias[0], count, alias[2], alias[3]];
}

type Plane = {
  slots: { choices: Record<number, number[]> }[];
  mounts: Record<number, [number, number, [number, string, number][]]>;
};
const planes = aircraft as unknown as Readonly<Record<number, Plane>>;
const sprites: Readonly<Record<string, number[]>> = atlas;

function item(source: string, name: string, count: number | null, slot?: number, flag = 0) {
  return { source, sources: [source], name, count, slot, flip: slot != null && name !== "Kh-31P",
    order: flag & 6 ? 2 : flag || Infinity };
}

// Team rows show the recorded upgrades, not the fixed equipment or defaults
// used by the forecast. One choice can reference several copies of a mount.
function stores(plane: Plane, id: number, source: string) {
  const mounts = plane.slots.find(s => Object.hasOwn(s.choices, id))?.choices[id] ?? [];
  return mounts.flatMap(mount => (plane.mounts[mount]?.[2] ?? []).map(([flag, name, count]) =>
    item(source, name, count, sprites[name]?.[0], flag)));
}

export function preferenceLoadouts(options: string[], ground = false, model?: number, airOptionIds?: (number | null)[]) {
  const plane = !ground && model != null ? planes[model] : undefined;
  const rows = options.flatMap((source, index) => {
    const id = airOptionIds?.[index];
    if (plane && id != null) {
      const resolved = stores(plane, id, source);
      if (resolved.length) return resolved;
    }
    // Older responses lack IDs. Keep unrepresented equipment as its original caption.
    const entry = ground || airOptionIds ? undefined : lookup(source);
    if (entry) return [item(source, String(entry[0]), Number(entry[1]), Number(entry[2]), Number(entry[3]))];
    const { name, count } = splitQuantity(loadoutCaption(source, !ground));
    return [item(source, name, count)];
  });
  return mergeLoadouts(rows).sort((a, b) => a.order - b.order);
}
