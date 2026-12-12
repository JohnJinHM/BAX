export function splitQuantity(label: string) {
  const parts = /^(\d+)\s*[×x]\s*(.+)$/i.exec(label);
  return parts ? { count: Number(parts[1]), name: parts[2] } : { count: null, name: label };
}

// Only combine quantified entries within one configuration. Keep the first row's
// position and icon, and all original captions for the slot-by-slot tooltip.
export function mergeLoadouts<T extends { name: string; count: number | null; sources: string[] }>(rows: T[]): T[] {
  const merged: T[] = [];
  for (const row of rows) {
    const same = merged.find(item => item.name === row.name && item.count != null);
    if (same && same.count != null && row.count != null) {
      same.count += row.count;
      for (const source of row.sources) if (!same.sources.includes(source)) same.sources.push(source);
    } else {
      merged.push(row);
    }
  }
  return merged;
}
