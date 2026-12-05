"""Prepare licensed ground textures and a separate terrain/cave demonstration."""
from pathlib import Path
import copy
import hashlib
import json
import math
import urllib.request

ROOT = Path(__file__).resolve().parents[1]


def download_soil(asset, name, tint, meters):
    destination = ROOT / "Assets/Textures/Terrain" / asset
    destination.mkdir(parents=True, exist_ok=True)
    layer = dict(name=name, tint=tint, tile_meters=meters)
    hashes = {}
    for channel, key in [("diff", "base_color"), ("nor_gl", "normal"), ("rough", "roughness")]:
        url = f"https://dl.polyhaven.org/file/ph-assets/Textures/jpg/2k/{asset}/{asset}_{channel}_2k.jpg"
        path = destination / f"{channel}.jpg"
        if not path.exists():
            urllib.request.urlretrieve(url, path)
        layer[key] = path.relative_to(ROOT / "Assets").as_posix()
        hashes[path.name] = hashlib.sha256(path.read_bytes()).hexdigest()
    (destination / "provenance.json").write_text(json.dumps(dict(source=f"https://polyhaven.com/a/{asset}", license="CC0-1.0", license_url="https://polyhaven.com/license", files=hashes), indent=2) + "\n", encoding="utf-8")
    return layer


def entity(template, identifier, name, position):
    value = copy.deepcopy(template)
    value.update(id=identifier, name=name, parent=None, enabled=True, body="Fixed",
                 velocity=[0, 0, 0], spawn_point=False, audio_listener=False,
                 interactable=False, navigation_obstacle=False)
    for key in ["class", "mesh", "collider", "gltf_asset", "audio", "footsteps", "lighting", "animator", "ragdoll", "camera", "player_input", "living", "rigid_body", "bone_socket", "joint", "navigation", "character_controller", "prefab", "ui_text"]:
        value.pop(key, None)
    value["transform"] = dict(position=position, rotation=[0, 0, 0], scale=[1, 1, 1])
    return value


def main():
    output = ROOT / "Assets/Scenes/vegetation.json"
    if output.exists():
        raise RuntimeError("Scene already exists; refusing to overwrite authored edits")
    layers = [download_soil("aerial_grass_rock", "Cobertura vegetal", [1, 1, 1], 8),
              download_soil("brown_mud_leaves_01", "Terra e folhas", [1, 1, 1], 3),
              download_soil("rock_boulder_dry", "Rocha", [1, 1, 1], 4)]
    fps = json.loads((ROOT / "Assets/Scenes/fps.json").read_text(encoding="utf-8"))
    player = copy.deepcopy(next(e for e in fps["entities"] if e.get("player_input")))
    player.update(id=91001, name="Explorador do terreno", parent=None)
    player["transform"]["position"] = [0, 2, 24]
    player["transform"]["rotation"] = [0, 0, 0]
    template = fps["entities"][0]
    spawn = entity(template, 91000, "SpawnPoint", [0, 0, 24])
    spawn["spawn_point"] = True
    size = 128
    heights = []
    for z in range(size + 1):
        for x in range(size + 1):
            wx, wz = x - size / 2, z - size / 2
            hills = 2.2 * math.sin(wx * .055) * math.sin(wz * .06)
            entrance_flat = max(0, 1 - math.hypot(wx - 20, wz) / 15)
            heights.append(round(hills * (1 - entrance_flat), 4))
    holes = [z * size + x for z in range(58, 70) for x in range(81, 88)]
    weights = {}
    for z in range(size + 1):
        for x in range(size + 1):
            wx, wz = x - size / 2, z - size / 2
            if abs(wx) < 1.8 or (14 < wx < 26 and abs(wz) < 9):
                weights[str(z * (size + 1) + x)] = [0, 255, 0, 0]
    catalog = json.loads((ROOT / "Assets/Models/Vegetation/GrassPack/catalog.json").read_text(encoding="utf-8"))
    cells = {}
    for z in range(-62, 62):
        for x in range(-62, 62):
            if abs(x) < 2 or math.hypot(x, z - 24) < 4 or (14 < x < 27 and abs(z) < 10):
                continue
            height = heights[(z + 64) * 129 + x + 64]
            cells[f"{x}:{z}"] = dict(x=x, z=z, reference_height=height, density=3.3)
    # A static tunnel shell: cross sections connect an open entrance to an interior.
    vertices, triangles = [], []
    rings, segments = 12, 32
    for ring in range(rings + 1):
        z = 6 - ring
        floor = -min(ring * .35, 3)
        for segment in range(segments + 1):
            angle = segment / segments * math.pi
            vertices.append([math.cos(angle) * 3, floor + math.sin(angle) * 3.4, z])
        vertices.extend([[-3, floor, z], [3, floor, z]])
    stride = segments + 3
    for ring in range(rings):
        for segment in range(segments):
            a, b = ring * stride + segment, (ring + 1) * stride + segment
            triangles.extend([[a, b + 1, b], [a, a + 1, b + 1]])
        a, b = ring * stride + segments + 1, (ring + 1) * stride + segments + 1
        triangles.extend([[a, b + 1, b], [a, a + 1, b + 1]])
    cave = entity(template, 91002, "Caverna · malha estática", [20, 0, 0])
    cave["surface_mesh"] = dict(vertices=vertices, triangles=triangles, material=layers[2], plantable=True, interior=True)
    cave["collider"] = dict(sensor=False, layer=1, friction=.8, restitution=0, surface="stone")
    mirror = entity(template, 91003, "Espelho · reflexão planar", [-5, 2, 10])
    mirror["transform"]["scale"] = [4, 3, .05]
    mirror["mesh"] = dict(primitive="Cube", tessellation=24, color=[.92, .92, .92], metallic=1, roughness=.01, emissive=[0, 0, 0])
    mirror["planar_reflection"] = dict(normal=[0, 0, 1], resolution_scale=.5)
    probe = entity(template, 91004, "Probe local · entrada", [0, 2, 18])
    probe["reflection_probe"] = dict(half_extents=[24, 14, 24], resolution=256)
    marker = entity(template, 91010, "Controle de reflexao", [-12, 2, 29])
    marker["transform"]["scale"] = [2, 2, 2]
    marker["mesh"] = dict(primitive="Sphere", tessellation=24, color=[.8, .02, .01], metallic=.1, roughness=.15, emissive=[0, 0, 0])
    scene = dict(version=1, name="Terreno e vegetação · Crysis", environment=dict(minutes=630, automatic=False, day_seconds=600, paused=False, exposure_ev100=12.5, auto_exposure=False,
                  wind=dict(enabled=True, velocity=[2, 0, .5], gust_strength=1, gust_frequency=.125, turbulence=.2, seed=17)),
                 terrain=dict(size=size, heights=heights, revision=1, holes=holes, paint=dict(layers=layers, weights=weights)),
                 world_bounds=dict(min=[-63, -12, -63], max=[63, 128, 63]),
                 entities=[spawn, player, cave, mirror, probe, marker], warnings=[],
                 vegetation=[dict(id=1, name="Prado · 15 variantes", enabled=True, seed=1337, surface="Terrain", species=catalog, cells=cells, soil_layers=[0])])
    output.write_text(json.dumps(scene, indent=2) + "\n", encoding="utf-8")
    print(f"Created {output}; {len(cells)} recipe cells, up to {sum(c['density'] for c in cells.values()):.0f} grass instances before validation")


if __name__ == "__main__":
    main()
