import { MessageError } from "../i18n";
import { BufferAttribute, type BufferGeometry } from "three";

import type { Bounds } from "./terrain";

function interpolate(nw: number, ne: number, sw: number, se: number, x: number, z: number) {
  return x + z <= 1 ? nw + x * (ne - nw) + z * (sw - nw) : se + (1 - x) * (sw - se) + (1 - z) * (ne - se);
}

function subdivideAttribute(
  source: ArrayLike<number>,
  size: number,
  target: Float32Array,
  start: number,
  corners: number[],
  divisions: number,
) {
  const [nw, ne, sw, se] = corners.map((i) => i * size);
  let write = start * size;
  for (let z = 0; z <= divisions; z++) {
    for (let x = 0; x <= divisions; x++) {
      for (let c = 0; c < size; c++) {
        target[write++] = interpolate(
          source[nw + c],
          source[ne + c],
          source[sw + c],
          source[se + c],
          x / divisions,
          z / divisions,
        );
      }
    }
  }
}

/** Subdivide only the cells whose baked terrain crosses a building. The road
 * exporter cuts its triangles on the same lattice, including the NE–SW diagonal. */
export function applyBuildingGround(
  geometry: BufferGeometry,
  bounds: Bounds,
  n: number,
  bytes: ArrayBuffer,
  surfaceHeight: (x: number, z: number) => number,
) {
  const words = new Uint16Array(bytes);
  const sub = words[1],
    side = sub + 1,
    record = 1 + side * side;
  if (words.length < 2 || words[0] !== n || sub !== 8 || (words.length - 2) % record !== 0) {
    throw new MessageError("建筑地面修正与地图网格不匹配");
  }
  const cells = new Map<number, Uint16Array>();
  for (let offset = 2; offset < words.length; offset += record) {
    const id = words[offset];
    if (id >= n * n || cells.has(id)) throw new MessageError("无效的建筑地面修正单元");
    cells.set(id, words.subarray(offset + 1, offset + record));
  }
  const pos = geometry.getAttribute("position"),
    uv = geometry.getAttribute("uv");
  const dx = (bounds.xmax - bounds.xmin) / n,
    dz = (bounds.zmax - bounds.zmin) / n;
  const corners = new Uint32Array((n + 1) * (n + 1));
  const count = pos.count + cells.size * side * side;
  const positions = new Float32Array(count * 3),
    uvs = new Float32Array(count * 2);
  positions.set(pos.array);
  uvs.set(uv.array);
  for (let i = 0; i < pos.count; i++) {
    const x = Math.round((pos.getX(i) - bounds.xmin) / dx),
      z = Math.round((pos.getZ(i) - bounds.zmin) / dz);
    corners[z * (n + 1) + x] = i;
  }
  const indices: number[] = [];
  const old = geometry.getIndex()!;
  for (let i = 0; i < old.count; i += 3) {
    const a = old.getX(i),
      b = old.getX(i + 1),
      c = old.getX(i + 2);
    const x = Math.floor(((pos.getX(a) + pos.getX(b) + pos.getX(c)) / 3 - bounds.xmin) / dx);
    const z = Math.floor(((pos.getZ(a) + pos.getZ(b) + pos.getZ(c)) / 3 - bounds.zmin) / dz);
    if (!cells.has(z * n + x)) indices.push(a, b, c);
  }
  let start = pos.count;
  for (const [cell, depth] of cells) {
    const x = cell % n,
      z = Math.floor(cell / n);
    const nw = z * (n + 1) + x;
    const ids = [corners[nw], corners[nw + 1], corners[nw + n + 1], corners[nw + n + 2]];
    subdivideAttribute(pos.array, 3, positions, start, ids, sub);
    subdivideAttribute(uv.array, 2, uvs, start, ids, sub);
    for (let j = 0; j <= sub; j++) {
      for (let i = 0; i <= sub; i++) {
        const a = start + j * side + i;
        positions[a * 3 + 1] -= depth[j * side + i] / 10;
        if (j === sub || i === sub) continue;
        indices.push(a, a + side, a + 1, a + 1, a + side, a + side + 1);
      }
    }
    start += side * side;
  }
  geometry.setAttribute("position", new BufferAttribute(positions, 3));
  geometry.setAttribute("uv", new BufferAttribute(uvs, 2));
  geometry.deleteAttribute("normal"); // Terrain shading uses the rendered face derivatives.
  geometry.setIndex(indices);
  geometry.computeBoundingBox();
  geometry.computeBoundingSphere();

  return (x: number, z: number) => {
    const base = surfaceHeight(x, z);
    const u = Math.max(0, Math.min(n, (x - bounds.xmin) / dx)),
      v = Math.max(0, Math.min(n, (z - bounds.zmin) / dz));
    const cx = Math.min(n - 1, Math.floor(u)),
      cz = Math.min(n - 1, Math.floor(v));
    const depth = cells.get(cz * n + cx);
    if (!depth) return base;
    const fx = (u - cx) * sub,
      fz = (v - cz) * sub;
    const i = Math.min(sub - 1, Math.floor(fx)),
      j = Math.min(sub - 1, Math.floor(fz)),
      k = j * side + i;
    return base - interpolate(depth[k], depth[k + 1], depth[k + side], depth[k + side + 1], fx - i, fz - j) / 10;
  };
}
