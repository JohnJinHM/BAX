"""Bake local terrain corrections under building roofs from the installed game's TerrainData.

Run with the BAX replay-map Python environment. All coordinates after extraction are
in viewer space (positive Z towards the south). No game files are used at runtime.
"""

import argparse
import gc
import json
import struct
import tempfile
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw
from replay_map_meshes import scene_mesh_triangles
from scipy.ndimage import distance_transform_edt, map_coordinates
from scipy.spatial.transform import Rotation

SUBDIVISIONS = 8


class MapGeometry:
    def __init__(self, folder):
        self.info = json.loads((folder / "map.json").read_bytes())
        data = (folder / (self.info["terrain"] or self.info["buildings"])).read_bytes()
        (size,) = struct.unpack_from("<I", data, 12)
        self.tree = json.loads(data[20 : 20 + size])
        self.buffer = memoryview(data)[28 + size :]
        bounds = self.info["bounds"]
        self.origin = np.array([bounds["xmin"], bounds["zmin"]])
        self.size = np.array(self.info["size"])
        if self.info["terrain"]:
            (terrain,) = [p for m in self.tree["meshes"] for p in m["primitives"] if "TEXCOORD_0" in p["attributes"]]
            xyz = self.accessor(terrain["attributes"]["POSITION"])
            xz = xyz[:, [0, 2]].astype(float)
            self.origin = xz.min(axis=0)
            self.size = np.ptp(xz, axis=0)
            n = round(len(xyz) ** 0.5) - 1
            ix, iz = np.rint((xz - self.origin) / self.size * n).astype(int).T
            self.grid = np.full((n + 1, n + 1), np.nan)
            self.grid[iz, ix] = xyz[:, 1]
            if not np.isfinite(self.grid).all():
                raise ValueError("terrain GLB is not a regular height grid")
        else:
            h = self.info["heights"]
            grid = np.fromfile(folder / "terrain-heights.bin", "<i2").reshape(h["rows"], h["cols"]) * h["scale"]
            x, z = np.meshgrid(*(np.linspace(0, span, 129) for span in self.size))
            self.grid = map_coordinates(
                grid,
                [(z + self.origin[1] - h["origin"][1]) / h["step"], (x + self.origin[0] - h["origin"][0]) / h["step"]],
                order=1,
                mode="nearest",
            )
        self.n = len(self.grid) - 1
        self.step = self.size / (self.n * SUBDIVISIONS)
        self.x, self.z = np.meshgrid(
            *(o + np.arange(self.n * SUBDIVISIONS + 1) * s for o, s in zip(self.origin, self.step))
        )

    def accessor(self, index):
        a = self.tree["accessors"][index]
        view = self.tree["bufferViews"][a["bufferView"]]
        dtype = {5121: "u1", 5123: "<u2", 5125: "<u4", 5126: "<f4"}[a["componentType"]]
        cols = {"SCALAR": 1, "VEC3": 3, "VEC4": 4}[a["type"]]
        return np.frombuffer(
            self.buffer, dtype, a["count"] * cols, view.get("byteOffset", 0) + a.get("byteOffset", 0)
        ).reshape(-1, cols)

    def buildings(self):
        for node in self.tree["nodes"]:
            if "mesh" not in node or not node.get("name", "").startswith("building_"):
                continue
            (primitive,) = self.tree["meshes"][node["mesh"]]["primitives"]
            pos = self.accessor(primitive["attributes"]["POSITION"])
            faces = pos[self.accessor(primitive["indices"]).reshape(-1, 3)].astype(float)
            normal = np.cross(faces[:, 1] - faces[:, 0], faces[:, 2] - faces[:, 0])
            roofs = faces[(normal[:, 1] > 0.001) & (np.ptp(faces[:, :, 1], axis=1) < 0.02)]
            if "extensions" in node:
                attrs = node["extensions"]["EXT_mesh_gpu_instancing"]["attributes"]
                axes = (
                    Rotation.from_quat(self.accessor(attrs["ROTATION"])).as_matrix()
                    * self.accessor(attrs["SCALE"])[:, None, :]
                )
                translations = self.accessor(attrs["TRANSLATION"])
            else:
                m = np.asarray(node.get("matrix", np.eye(4).flatten())).reshape(4, 4).T
                axes, translations = [m[:3, :3]], [m[:3, 3]]
            for axis, root in zip(axes, translations):
                yield roofs @ axis.T + root, root, node["name"].startswith("building_Ship_")


def native_ground(geometry, level, archive, scratch):
    from export_airbase import serialized, world_matrix

    sources = {}
    for obj in level.objects.values():
        if obj.type.name == "Terrain":
            terrain = obj.read()
            go = terrain.m_GameObject.deref().read()
            # The game enables terrain at runtime. Some scenes only ship the
            # tree terrain copy. The low-resolution distant backdrop is separate.
            if not go.m_Name.startswith(("tile_terrain_", "tree_terrain_")):
                continue
            matrix = world_matrix(go)
            if not np.allclose(matrix[:3, :3], np.eye(3)):
                raise ValueError("unexpected rotated or scaled Unity terrain")
            ptr = terrain.m_TerrainData
            filename = level.externals[ptr.m_FileID - 1].path
            sources.setdefault(filename, []).append(
                (ptr.m_PathID, matrix[:3, 3], go.m_Name.startswith("tile_terrain_"))
            )
    grid = np.full(geometry.x.shape, np.nan, dtype=np.float32)
    spacing = np.full_like(grid, np.inf)
    for filename, tiles in sources.items():
        assets = serialized(archive.extract(filename, scratch))
        for path, (x0, y0, z0), is_tile in tiles:
            h = assets.objects[path].read().m_Heightmap
            n = h.m_Resolution
            x = (geometry.x - x0) / h.m_Scale.x
            z = (-geometry.z - z0) / h.m_Scale.z
            # The distant backdrop overlaps the playable terrain. Prefer the
            # finest visible tile at each point, irrespective of archive order.
            resolution = max(h.m_Scale.x, h.m_Scale.z) + (0 if is_tile else 10000)
            hit = (x >= 0) & (z >= 0) & (x <= n - 1) & (z <= n - 1) & (resolution < spacing)
            if hit.any():
                samples = np.asarray(h.m_Heights, dtype=np.float32).reshape(n, n)
                grid[hit] = map_coordinates(samples, [z[hit], x[hit]], order=1) * (h.m_Scale.y / 32767) + y0
                spacing[hit] = resolution
        del assets
        gc.collect()
    mask = Image.new("1", (grid.shape[1], grid.shape[0]))
    draw = ImageDraw.Draw(mask)
    for triangles in scene_mesh_triangles(level, archive, scratch, ("road_bridge_",)):
        uv = (triangles[:, :, [0, 2]] * [1, -1] - geometry.origin) / geometry.step
        points = np.concatenate([uv, uv.mean(axis=1, keepdims=True)], axis=1)
        y = triangles[:, :, 1]
        elevations = np.column_stack([y, y.mean(axis=1)])
        soil = triangle_height(grid, points[:, :, 0], points[:, :, 1])
        # The mesh includes approaches and submerged piers as well as the deck.
        for tri in uv[np.any(elevations > soil + 1, axis=1)]:
            draw.polygon(tri.ravel().tolist(), fill=1)
    return grid, np.asarray(mask)


def triangle_height(grid, u, v):
    u = np.clip(u, 0, grid.shape[1] - 1)
    v = np.clip(v, 0, grid.shape[0] - 1)
    i = np.minimum(u.astype(int), grid.shape[1] - 2)
    j = np.minimum(v.astype(int), grid.shape[0] - 2)
    x, z = u - i, v - j
    nw, ne, sw, se = grid[j, i], grid[j, i + 1], grid[j + 1, i], grid[j + 1, i + 1]
    return np.where(x + z <= 1, nw + x * (ne - nw) + z * (sw - nw), se + (1 - x) * (sw - se) + (1 - z) * (ne - se))


def roof_samples(roofs, origin, step):
    """Vertices of the intersections between a roof and the fine terrain triangles.

    Both surfaces are planes on each intersection polygon, so their greatest
    vertical separation is attained at one of these points.
    """
    points = []
    for face in roofs:
        uv = (face[:, [0, 2]] - origin) / step
        points.append(face)
        edges = np.roll(uv, -1, axis=0) - uv
        # All three families of fine-grid edges, including the NE–SW diagonal.
        for i, edge in enumerate(edges):
            for start, delta in zip([*uv[i], uv[i].sum()], [*edge, edge.sum()]):
                if abs(delta) < 1e-8:
                    continue
                lo, hi = sorted([start, start + delta])
                lines = np.arange(np.ceil(lo), np.floor(hi) + 1)
                t = (lines - start) / delta
                points.append(face[i] + t[:, None] * (face[(i + 1) % 3] - face[i]))
        lower, upper = np.ceil(uv.min(axis=0)).astype(int), np.floor(uv.max(axis=0)).astype(int)
        x, z = np.meshgrid(np.arange(lower[0], upper[0] + 1), np.arange(lower[1], upper[1] + 1))
        inside = np.column_stack([x.ravel(), z.ravel()])
        basis = (uv[1:] - uv[0]).T
        if len(inside) and abs(np.linalg.det(basis)) > 1e-9:
            bary = (inside - uv[0]) @ np.linalg.inv(basis).T
            bary = bary[(bary.min(axis=1) >= 0) & (bary.sum(axis=1) <= 1)]
            points.append(face[0] + bary @ (face[1:] - face[0]))
    return np.concatenate(points)


def corrections(geometry, native, bridges):
    step, sub = geometry.step, SUBDIVISIONS
    v, u = np.indices(native.shape)
    original = triangle_height(geometry.grid, u / sub, v / sub)
    footprint = Image.new("1", (native.shape[1], native.shape[0]))
    draw = ImageDraw.Draw(footprint)
    water_level = Image.new("F", footprint.size, float("nan"))
    draw_water = ImageDraw.Draw(water_level)
    roof_limit = Image.new("F", footprint.size, float("nan"))
    draw_limit = ImageDraw.Draw(roof_limit)
    candidates = []
    for building_id, (roofs, root, ship) in enumerate(geometry.buildings()):
        if not len(roofs):
            continue
        plan = (roofs[:, :, [0, 2]] - geometry.origin) / step
        xmin, zmin = np.floor(plan.min(axis=(0, 1)) / sub).astype(int)
        xmax, zmax = np.ceil(plan.max(axis=(0, 1)) / sub).astype(int)
        # Outside the mesh there is no terrain to intersect.
        if xmax < 0 or zmax < 0 or xmin > geometry.n or zmin > geometry.n:
            continue
        block = geometry.grid[max(0, zmin) : zmax + 1, max(0, xmin) : xmax + 1]
        if block.max() < roofs[:, :, 1].min() - 0.25:
            continue
        points = roof_samples(roofs, geometry.origin, step)
        coords = (points[:, [0, 2]] - geometry.origin) / step
        inside = np.all((coords >= 0) & (coords <= geometry.n * sub), axis=1)
        coords, y = coords[inside], points[inside, 1]
        if not len(y):
            continue
        old = triangle_height(original, *coords.T)
        over = old - y
        if over.max() <= 0.25:
            continue
        true_ground = triangle_height(native, *coords.T)
        root_uv = (root[[0, 2]] - geometry.origin) / step
        # A roof crossing on a raised platform is not evidence to cut its support.
        grounded = abs(triangle_height(native, *root_uv) - root[1]) <= 5
        waterline = None
        if ship:
            # Port ships are enterable building templates. Their placement is
            # near the water surface, while TerrainData describes the seabed.
            ix, iz = np.rint(root_uv / sub).astype(int)
            radius = np.ceil(250 / (step * sub)).astype(int)
            x0, z0 = np.maximum(0, [ix, iz] - radius)
            x1, z1 = np.minimum(geometry.n, [ix, iz] + radius)
            j, i = np.mgrid[z0 : z1 + 1, x0 : x1 + 1]
            distance = np.hypot((i - root_uv[0] / sub) * step[0] * sub, (j - root_uv[1] / sub) * step[1] * sub)
            ring = geometry.grid[j, i][(distance > 80) & (distance < 250)]
            if ring.size:
                level = np.percentile(ring, 25)
                if root[1] - 4 <= level <= root[1] + 1:
                    waterline = float(level)
        if (grounded or waterline is not None) and np.any((over > 0.25) & (true_ground < y - 0.25)):
            for tri in plan:
                draw.polygon(tri.ravel().tolist(), fill=1)
                if waterline is not None:
                    draw_water.polygon(tri.ravel().tolist(), fill=waterline)
            if grounded and np.any(true_ground > y - 0.5):
                # A simplified low roof can itself cut into a genuine slope.
                # Grade a small pad there, with a two-metre limit on excavation.
                for tri, face in zip(plan, roofs):
                    draw_limit.polygon(tri.ravel().tolist(), fill=float(face[:, 1].min() - 0.75))
        candidates.append((building_id, coords, y, float(over.max())))
    footprint = np.asarray(footprint)
    depth = np.zeros_like(original)
    if footprint.any():
        surface = native
        levels = np.asarray(water_level)
        if np.isfinite(levels).any():
            distance, nearest = distance_transform_edt(~np.isfinite(levels), sampling=step[::-1], return_indices=True)
            surface = np.where(distance < 32 + 2 * max(step), np.maximum(native, levels[tuple(nearest)]), native)
        cap = np.asarray(roof_limit)
        if np.isfinite(cap).any():
            distance, nearest = distance_transform_edt(~np.isfinite(cap), sampling=step[::-1], return_indices=True)
            cut = np.clip(surface - cap[tuple(nearest)], 0, 2)
            surface = surface - cut * np.clip(2 - distance / max(step), 0, 1)
        distance = distance_transform_edt(~footprint, sampling=step[::-1])
        weight = np.clip(1 - (distance - max(step) * 1.5) / 32, 0, 1)
        weight *= weight * (3 - 2 * weight)
        if bridges.any():
            # Keep the entire native bridge deck and its adjacent fine triangles
            # at the original elevation, including quantization at the road edge.
            distance = distance_transform_edt(~bridges, sampling=step[::-1])
            weight *= np.clip((distance - 1.5 * np.linalg.norm(step)) / max(step), 0, 1)
        depth = np.where(np.isfinite(surface), np.maximum(0, original - surface) * weight, 0)
    depth = np.rint(depth * 10).astype("<u2")
    after = original - depth / 10
    stats = []
    for building_id, coords, y, before in candidates:
        post = triangle_height(after, *coords.T) - y
        stats.append((building_id, round(before, 3), round(float(post.max()), 3)))
    return depth, stats


def write_detail(folder, geometry, depth):
    # Sparse square cells in the same NW/NE/SW triangulation as the viewer.
    # Changes are downward offsets in decimetres; edges shared with an
    # unrefined neighbour are exactly zero.
    sub = SUBDIVISIONS
    parts = [struct.pack("<HH", geometry.n, sub)]
    for z in range(geometry.n):
        for x in range(geometry.n):
            cell = depth[z * sub : z * sub + sub + 1, x * sub : x * sub + sub + 1]
            if cell.any():
                parts.extend([struct.pack("<H", z * geometry.n + x), cell.tobytes()])
    name = "building-ground.bin"
    if len(parts) > 1:
        (folder / name).write_bytes(b"".join(parts))
        geometry.info["buildingGround"] = name
    else:
        (folder / name).unlink(missing_ok=True)
        geometry.info.pop("buildingGround", None)
    (folder / "map.json").write_text(
        json.dumps(geometry.info, ensure_ascii=False, separators=(",", ":")) + "\n", encoding="utf-8"
    )
    return (len(parts) - 1) // 2


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--game", required=True, type=Path)
    parser.add_argument("--maps", type=Path, default=Path("public/replay-maps"))
    parser.add_argument("--scene")
    args = parser.parse_args()
    from export_airbase import PlayerArchive, serialized

    archive = PlayerArchive(args.game / "BrokenArrow_Data/data.unity3d")
    with tempfile.TemporaryDirectory() as temp:
        managers = serialized(archive.extract("globalgamemanagers", Path(temp)))
        scenes = next(o.read().scenes for o in managers.objects.values() if o.type.name == "BuildSettings")
    for entry in json.loads((args.maps / "index.json").read_bytes()):
        scene = entry["scene"]
        if args.scene and scene != args.scene:
            continue
        folder = args.maps / entry["slug"]
        geometry = MapGeometry(folder)
        with tempfile.TemporaryDirectory() as temp:
            scratch = Path(temp)
            level = serialized(archive.extract(f"level{scenes.index('Assets/Scenes/' + scene + '.unity')}", scratch))
            native, bridges = native_ground(geometry, level, archive, scratch)
        if not np.isfinite(native).any():
            raise ValueError(f"{scene}: no playable TerrainData found")
        depth, stats = corrections(geometry, native, bridges)
        count = write_detail(folder, geometry, depth)
        print(
            f"{scene}: {len(stats)} roof intersections -> {sum(s[2] > 0.25 for s in stats)}, {count} refined cells",
            flush=True,
        )


if __name__ == "__main__":
    main()
