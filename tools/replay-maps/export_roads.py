"""Export the installed game's road surfaces onto BAX's packed replay maps.

Run after pack_maps.py from the repository root:
python tools/replay-maps/export_roads.py --game <broken_arrow>
The output has no dependencies on the game or its textures at runtime.
"""
import argparse
import gc
import gzip
import json
from pathlib import Path
import struct
import tempfile

import numpy as np
import shapely
from PIL import Image, ImageDraw
from rasterio.features import shapes
from scipy.ndimage import maximum_filter
from shapely.geometry import shape
from xml.etree import ElementTree as ET

from replay_map_meshes import scene_mesh_triangles


def supplemental_surfaces(road, folder, size, svg_out):
    """Trace the baked apron/runway class and any road without a nearby native surface."""
    classes = np.asarray(Image.open(folder / "terrain-classes.png"))
    h, w = classes.shape
    scale = size / [w, h]
    mask = Image.new("L", (w, h))
    draw = ImageDraw.Draw(mask)
    projected = road / scale
    projected[:, :, 1] = h - projected[:, :, 1]
    for tri in projected:
        draw.polygon(tri.ravel().tolist(), fill=255)
    # The class bake includes shoulders up to three cells beyond the road surface.
    # Retain a short overlap where a missing section meets the native mesh.
    uncovered = (classes == 6) & (maximum_filter(np.asarray(mask), size=9) == 0)
    fallback = ((classes == 6) & maximum_filter(uncovered, size=11)) | (classes == 8)
    svg = ET.Element("svg", xmlns="http://www.w3.org/2000/svg", viewBox=f"0 0 {w} {h}")
    triangles = []
    for feature, _ in shapes(fallback.astype("uint8"), mask=fallback):
        polygon = shape(feature).buffer(0).simplify(0.8, preserve_topology=True)
        for poly in shapely.get_parts(polygon):
            if poly.area == 0:
                continue
            rings = (poly.exterior, *poly.interiors)
            path = "".join("M" + " ".join(f"{x:g},{y:g}" for x, y in r.coords[:-1]) + "Z" for r in rings)
            ET.SubElement(svg, "path", d=path, attrib={"fill-rule": "evenodd"})
            parts = shapely.get_parts(shapely.constrained_delaunay_triangles(poly))
            coords = shapely.get_coordinates(parts).reshape(-1, 4, 2)[:, :3].copy()
            coords[:, :, 1] = h - coords[:, :, 1]
            triangles.append(coords * scale)
    if svg_out and triangles:
        svg_out.mkdir(parents=True, exist_ok=True)
        ET.ElementTree(svg).write(svg_out / (folder.name + ".svg"), encoding="utf-8")
    return triangles


def terrain_faces(size, segments, detail):
    def faces(x, y):
        grid = np.stack([x, y], axis=-1)
        nw, ne, sw, se = grid[:-1, :-1], grid[:-1, 1:], grid[1:, :-1], grid[1:, 1:]
        return np.stack([nw, sw, ne, ne, sw, se], axis=2).reshape(-1, 2, 3, 2)

    grid = faces(*np.meshgrid(*(np.linspace(0, span, segments + 1) for span in size)))
    if detail is None:
        return grid.reshape(-1, 3, 2)
    values = np.frombuffer(detail, dtype="<u2")
    n, sub = map(int, values[:2])
    if n != segments:
        raise ValueError("Building ground and road grid dimensions disagree")
    edited = values[2:].reshape(-1, 1 + (sub + 1) ** 2)[:, 0]
    keep = np.ones(n * n, dtype=bool)
    keep[edited] = False
    local = faces(*np.meshgrid(*(np.linspace(0, span / n, sub + 1) for span in size))).reshape(-1, 3, 2)
    starts = grid[edited, 0, 0, :]
    refined = starts[:, None, None, :] + local[None, :, :, :]
    return np.concatenate([grid[keep].reshape(-1, 3, 2), refined.reshape(-1, 3, 2)])


def pack(triangles, size, segments, detail=None):
    # North-up horizontal coordinates. Split at the actual terrain triangles so the overlay
    # follows valleys and ridges, including at grazing camera angles.
    triangles[:, :, 1] = size[1] - triangles[:, :, 1]
    polys = shapely.polygons(triangles)
    polys = polys[shapely.area(polys) > 0.01]
    cells = shapely.polygons(terrain_faces(size,segments,detail))
    i, j = shapely.STRtree(cells).query(polys, predicate="intersects")
    parts = shapely.intersection(polys[i], cells[j])
    rings = shapely.get_exterior_ring(parts[shapely.area(parts) > 0.01])
    coords, groups = shapely.get_coordinates(rings, return_index=True)
    lengths = np.bincount(groups)
    starts = np.cumsum(lengths) - lengths
    # The intersection of two triangles is convex. Triangulate it as a fan.
    faces = []
    for k in range(1, int(lengths.max()) - 2):
        start = starts[lengths >= k + 3]
        faces.append(np.stack([start, start + k, start + k + 1], axis=1))
    quantized = np.rint(coords / size * 65535).clip(0, 65535).astype("<u2")
    vertices, inverse = np.unique(quantized, axis=0, return_inverse=True)
    indices = inverse[np.concatenate(faces)].astype("<u2" if len(vertices) <= 65536 else "<u4")
    header = struct.pack("<II", len(vertices), indices.size)
    return gzip.compress(header + vertices.tobytes() + indices.tobytes(), compresslevel=6, mtime=0)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--game", required=True, type=Path)
    parser.add_argument("--maps", type=Path, default=Path("public/replay-maps"))
    parser.add_argument("--scene")
    parser.add_argument("--svg-out", type=Path, help="Also save the traced supplemental paths as standalone SVGs")
    args = parser.parse_args()
    from export_airbase import PlayerArchive, serialized

    archive = PlayerArchive(args.game / "BrokenArrow_Data/data.unity3d")
    with tempfile.TemporaryDirectory() as temp:
        managers = serialized(archive.extract("globalgamemanagers", Path(temp)))
        scenes = next(o.read().scenes for o in managers.objects.values() if o.type.name == "BuildSettings")
    for entry in json.loads((args.maps / "index.json").read_bytes()):
        if args.scene and entry["scene"] != args.scene:
            continue
        folder = args.maps / entry["slug"]
        info = json.loads((folder / "map.json").read_bytes())
        n = 128  # heightfieldTerrain in maps.ts
        if info["terrain"]:
            glb = (folder / info["terrain"]).read_bytes()
            length, = struct.unpack_from("<I", glb, 12)
            tree = json.loads(glb[20:20 + length])
            ground, = [p for mesh in tree["meshes"] for p in mesh["primitives"] if "TEXCOORD_0" in p["attributes"]]
            n = round(tree["accessors"][ground["attributes"]["POSITION"]]["count"] ** 0.5) - 1
        with tempfile.TemporaryDirectory() as temp:
            level = serialized(archive.extract(f"level{scenes.index('Assets/Scenes/' + entry['scene'] + '.unity')}", Path(temp)))
            meshes = scene_mesh_triangles(level, archive, Path(temp), ("road_geo_", "airport_0_", "road_bridge_"))
            road = np.concatenate([triangles[:, :, [0, 2]] for triangles in meshes])
        size = np.asarray(info["size"])
        supplemental = supplemental_surfaces(road, folder, size, args.svg_out)
        detail = (folder / info["buildingGround"]).read_bytes() if info.get("buildingGround") else None
        data = pack(np.concatenate([road, *supplemental]), size, n, detail)
        (folder / "roads.bin.gz").write_bytes(data)
        info["roads"] = "roads.bin.gz"
        (folder / "map.json").write_text(json.dumps(info, ensure_ascii=False, separators=(",", ":")) + "\n", encoding="utf-8")
        print(f"{entry['scene']}: {len(road):,} source triangles, {len(data):,} bytes", flush=True)
        gc.collect()


if __name__ == "__main__":
    main()
