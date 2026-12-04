"""Create a reusable Living-based character prefab and add one sample instance."""
import copy
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def main():
    path = ROOT / "Assets/Scenes/fps.json"
    scene = json.loads(path.read_text(encoding="utf-8"))
    player = next(entity for entity in scene["entities"] if entity.get("player_input"))
    prototype = copy.deepcopy(next(entity for entity in scene["entities"] if entity["id"] == 5200))

    def empty(identifier, name, parent=None, position=(0, 0, 0), scale=(1, 1, 1)):
        entity = copy.deepcopy(prototype)
        for key in ["class", "gltf_asset", "mesh", "collider", "rigid_body", "camera", "player_input", "audio", "footsteps", "navigation", "lighting", "bone_socket", "animator"]:
            entity.pop(key, None)
        entity.update(id=identifier, name=name, body="Fixed", enabled=True, spawn_point=False,
                      audio_listener=False, interactable=False, navigation_obstacle=False)
        entity["transform"] = dict(position=list(position), rotation=[0, 0, 0], scale=list(scale))
        if parent is not None:
            entity["parent"] = parent
        else:
            entity.pop("parent", None)
        return entity

    names = ["Armed Soldier / Living", "Soldier / animated rig", "M4A1 / WeaponR socket", "Soldier / collision"]
    previous = {entity["name"]: entity["id"] for entity in scene["entities"] if entity["name"] in names}
    next_id = max(entity["id"] for entity in scene["entities"]) + 1
    identifiers = []
    for name in names:
        if name in previous:
            identifiers.append(previous[name])
        else:
            identifiers.append(next_id)
            next_id += 1
    root_id, rig_id, gun_id, collision_id = identifiers
    root = empty(root_id, names[0])
    root["living"] = dict(health=100, speed=0)
    root["class"] = dict(rust_type="tdark_sandbox::gameplay::fps::Target", properties=dict(respawn_remaining=0))
    rig = empty(rig_id, names[1], root_id)
    rig["gltf_asset"] = "Models/Characters/Soldier/Soldier-optimized.glb"
    rig["animator"] = dict(asset=rig["gltf_asset"], clip=1, speed=1, duration_seconds=3, foot_markers=[])
    gun = empty(gun_id, names[2], rig_id)
    gun["gltf_asset"] = "Models/Weapons/M4A1/M4A1-grip.glb"
    gun["bone_socket"] = dict(rig=rig_id, bone="WeaponR")
    collision = empty(collision_id, names[3], root_id, position=(0, .89, 0), scale=(.55, 1.78, .55))
    collision["collider"] = copy.deepcopy(player["collider"])
    entities = [root, rig, gun, collision]
    prefab_path = ROOT / "Assets/Prefabs/Characters/ArmedSoldier.prefab.json"
    prefab_path.parent.mkdir(parents=True, exist_ok=True)
    prefab_path.write_text(json.dumps(dict(version=1, root=root_id, entities=entities), ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    instance = copy.deepcopy(entities)
    instance[0]["transform"]["position"] = [-4, .02, -5]
    instance[0]["transform"]["rotation"] = [0, 25, 0]
    instance[0]["prefab"] = "Prefabs/Characters/ArmedSoldier.prefab.json"
    scene["entities"] = [entity for entity in scene["entities"] if entity["name"] not in names] + instance
    path.write_text(json.dumps(scene, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    reflection_path = ROOT / "Assets/Scenes/humanoid-reflections.json"
    if not reflection_path.exists():
        reflection = json.loads((ROOT / "Assets/Scenes/reflections.json").read_text(encoding="utf-8"))
        reflection["name"] = "RT / Armed humanoid behind the camera"
        reflection["entities"] = [entity for entity in reflection["entities"] if entity.get("gltf_asset") != "flight-helmet/FlightHelmet.gltf"]
        reflected = copy.deepcopy(entities)
        reflected[0]["name"] = "FORA DA CÂMERA / Armed Soldier"
        reflected[0]["transform"]["position"] = [.8, .02, 6.2]
        reflected[0]["transform"]["rotation"] = [0, 180, 0]
        reflection["entities"].extend(reflected)
        reflection_path.write_text(json.dumps(reflection, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(f"Armed Soldier prefab and scene sample saved: {identifiers}")


if __name__ == "__main__":
    main()
