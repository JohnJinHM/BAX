import icons from "./preference-icons.json";

// Exact game captions → [forecast label, quantity, sprite row, role].
const catalog: Readonly<Record<string, readonly (string | number)[]>> = icons;
export function preferenceLoadouts(options: string[], ground = false) {
  return options.map(source => {
    const [name, count, slot, role] = !ground && Object.hasOwn(catalog, source) ? catalog[source] : [];
    const flag = Number(role);
    // Kh-31P uses the ammunition sprite; only the weapon HUD sprites face backwards.
    return { source, name, count, slot, flip: slot != null && name !== "Kh-31P", arm: flag === 1, order: flag & 6 ? 2 : flag || Infinity };
  }).sort((a, b) => a.order - b.order);
}
