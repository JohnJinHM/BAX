"""Store identity shared by the forecast catalog and HUD atlas importers."""

# In 1.3.0 these weapons have distinct mount art, but their ammunition HUD
# names identify only the base bomb. Keep the mount's own variant name.
DISTINCT_BOMB_MOUNTS = {"PBK-500U", "FAB-250ShL", "FAB-500ShL", "Mk82 Snakeye"}


def store_label(ammo, weapon):
    mount = weapon["HUDName"].strip()
    if ammo["Name"].startswith("Bomb ") and mount in DISTINCT_BOMB_MOUNTS:
        return mount
    return ammo["HUDName"] or ammo["Name"]
