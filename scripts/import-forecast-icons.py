"""Build the small HUD silhouettes for the forecast. Requires Pillow.

python scripts/import-forecast-icons.py <BA-Units/output> <BA-DeckEditor/public/assets>
"""
import json
import sys
from collections import Counter, defaultdict
from pathlib import Path

from PIL import Image
from forecast_store import store_label

repo = Path(__file__).resolve().parents[1]
tables = Path(sys.argv[1]) / "tables"
assets = Path(sys.argv[2])
catalog = json.loads((repo / "src-tauri/src/air/forecast-catalog.json").read_bytes())
roles = {name: role for plane in catalog.values() for _, _, loads in plane["mounts"].values()
         for role, name, _ in loads}


def table(name):
    return json.loads((tables / f"{name}.json").read_bytes())


ammo = {a["Id"]: a for a in table("Ammunitions")}
weapons = {w["Id"]: w for w in table("Weapons")}
icons = defaultdict(Counter)
for link in table("WeaponAmmunitions"):
    if str(link["UnitId"]) in catalog and link["Quantity"] > 0:
        w = weapons[link["WeaponId"]]
        name = store_label(ammo[link["AmmunitionId"]], w)
        if name in roles:
            icons[name][w["HUDIcon"]] += 1
        gun = (w["HUDName"] or w["Name"]).strip()
        if roles.get(gun) == 32:
            icons[gun][w["HUDIcon"]] += 1

# The 1.3.0 KH31P weapon texture is corrupt. Its ammunition HUD asset is intact.
overrides = {"Kh-31P": "ammo/AMMO_KH31.png"}
width, height = 84, 36  # 3x the displayed cell (28 x 12 CSS pixels)
atlas = Image.new("L", (width, height * len(roles)))
index = {}
for i, (name, role) in enumerate(sorted(roles.items())):
    asset = min(icons[name], key=lambda k: (-icons[name][k], k))
    source = assets / overrides.get(name, f"weapons/{asset}.png")
    mask = Image.open(source).convert("RGBA").getchannel("A")
    bounds = mask.point(lambda alpha: 255 if alpha > 32 else 0).getbbox()
    if not bounds:
        raise ValueError(f"Empty icon: {source}")
    mask = mask.crop(bounds)
    mask.thumbnail((width - 4, height - 2), Image.Resampling.LANCZOS)
    atlas.paste(mask, ((width - mask.width) // 2, i * height + (height - mask.height) // 2))
    index[name] = [i, role]

out = repo / "public/ui-icons/air"
out.mkdir(parents=True, exist_ok=True)
sprite = Image.new("LA", atlas.size, (255, 0))
sprite.putalpha(atlas)
sprite.save(out / "forecast-loadouts.png", optimize=True)
(repo / "src/overlay/forecast-loadouts.json").write_text(
    "{\n" + ",\n".join(f"  {json.dumps(k)}: {v}" for k, v in index.items()) + "\n}\n",
    encoding="utf8")
