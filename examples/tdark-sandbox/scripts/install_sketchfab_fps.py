"""Connect the converted models to the FPS scene using actual exported clip times."""
import copy
import json
from pathlib import Path
import struct

ROOT = Path(__file__).resolve().parents[1]


def clips(path):
    with path.open("rb") as file:
        file.seek(12)
        size, kind = struct.unpack("<II", file.read(8))
        document = json.loads(file.read(size))
    return {animation["name"]: dict(clip=index, duration=max(
        document["accessors"][sampler["input"]]["max"][0] for sampler in animation["samplers"]))
        for index, animation in enumerate(document.get("animations", []))}


def save(path, value):
    path.write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def main():
    path = ROOT / "Assets/Scenes/fps.json"
    scene = json.loads(path.read_text(encoding="utf-8"))
    weapon = next(entity for entity in scene["entities"] if entity.get("class", {}).get("rust_type", "").endswith("::Rifle"))
    weapon["name"] = "M4 / FPS arms and animations / BarcodeGames"
    weapon["gltf_asset"] = "Models/Weapons/M4Fps/M4Fps.glb"
    animations = clips(ROOT / "Assets" / weapon["gltf_asset"])
    weapon["class"]["properties"]["animations"] = animations
    weapon["transform"] = dict(position=[0, 0, 0], rotation=[0, 0, 0], scale=[1, 1, 1])
    idle = animations["Idle"]
    weapon["animator"] = dict(asset=weapon["gltf_asset"], clip=idle["clip"], duration_seconds=idle["duration"],
                              speed=1, foot_markers=[], once=True, restart=0)
    rig = next(entity for entity in scene["entities"] if entity["name"] == "Soldier / animated rig")
    rig["gltf_asset"] = "Models/Characters/TacticalSoldier/TacticalSoldier.glb"
    animations = clips(ROOT / "Assets" / rig["gltf_asset"])
    idle = animations["Rifle idle (low ready)"]
    rig["animator"] = dict(asset=rig["gltf_asset"], clip=idle["clip"], duration_seconds=idle["duration"],
                           speed=1, foot_markers=[], once=False, restart=0)
    soldier = next(entity for entity in scene["entities"] if entity["id"] == rig["parent"])
    gun = next(entity for entity in scene["entities"] if entity.get("bone_socket", {}).get("rig") == rig["id"])
    correction = json.loads((ROOT / "Assets/Models/Characters/TacticalSoldier/socket-correction.json").read_text(encoding="utf-8"))
    gun["transform"]["rotation"] = correction["rotation_degrees"]
    flash = next(entity for entity in scene["entities"] if entity["name"] == "Soldier / muzzle flash")
    flash["transform"]["position"] = [-0.18 / 0.55, 0.3 / 1.78, 0.95 / 0.55]
    player = next(entity for entity in scene["entities"] if entity.get("player_input"))
    soldier["footsteps"] = copy.deepcopy(player["footsteps"])
    soldier["footsteps"].update(animation_source=dict(id=rig["id"]), volume=0.35, distance=0)
    soldier["class"]["properties"]["animations"] = {
        "Idle": animations["Rifle idle (low ready)"], "Walk": animations["Rifle walk (aiming)"],
        "Fire": animations["Rifle fire (single)"], "Reload": animations["Rifle reload"],
    }
    save(path, scene)
    prefab = json.loads((ROOT / "Assets/Prefabs/Characters/ArmedSoldier.prefab.json").read_text(encoding="utf-8"))
    for entity in prefab["entities"]:
        replacement = next((current for current in scene["entities"] if current["id"] == entity["id"]), None)
        if replacement is not None:
            transform = entity["transform"] if entity["id"] == prefab["root"] else replacement["transform"]
            entity.update(copy.deepcopy(replacement))
            entity["transform"] = transform
            entity.pop("prefab", None)
    save(ROOT / "Assets/Prefabs/Characters/ArmedSoldier.prefab.json", prefab)
    index = json.loads((ROOT / "assets-index.json").read_text(encoding="utf-8"))
    for folder in ["Weapons/M4Fps", "Characters/TacticalSoldier"]:
        info = json.loads((ROOT / "Assets/Models" / folder / "provenance.json").read_text(encoding="utf-8"))
        index["entries"] = [entry for entry in index["entries"] if entry["source"] != info["source"]]
        index["entries"].append(dict(name=info["title"], author=info["author"], source=info["source"], license="CC-BY-4.0",
                                     license_url=info["license_url"], account_required=True, bundled=True))
    save(ROOT / "assets-index.json", index)
    print("Sketchfab models, actual clip durations, prefab and attribution connected to the FPS.")


if __name__ == "__main__":
    main()
