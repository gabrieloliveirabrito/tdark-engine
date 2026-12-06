"""Expand the existing FPS scene without regenerating its models or other scenes."""
import copy
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def save(path, value):
    path.write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def main():
    path = ROOT / "Assets/Scenes/fps.json"
    scene = json.loads(path.read_text(encoding="utf-8"))
    scene["name"] = "TDark / Campo tático FPS"
    scene["terrain"] = dict(size=96, revision=scene["terrain"].get("revision", 0) + 1)
    scene["world_bounds"] = dict(min=[-45.5, -12, -45.5], max=[45.5, 128, 45.5])
    entities = scene["entities"]
    player = next(e for e in entities if e.get("player_input"))
    player["transform"]["position"] = [0, 1, 14]
    floor = next(e for e in entities if e["id"] == 5005)
    floor["transform"]["scale"] = [95, 0.05, 95]
    floor["mesh"]["roughness"] = 0.8
    # Stable names make reauthoring idempotent and preserve unrelated scene edits.
    generated = {e["name"]: e for e in entities if e["name"].startswith("Arena / ")}
    entities[:] = [e for e in entities if not e["name"].startswith("Arena / ")]
    next_id = max(e["id"] for e in entities + list(generated.values())) + 1

    def block(name, position, size, color, collider=True):
        nonlocal next_id
        name = "Arena / " + name
        entity = copy.deepcopy(floor)
        entity["id"] = generated[name]["id"] if name in generated else next_id
        if name not in generated:
            next_id += 1
        entity["name"] = name
        entity["transform"] = dict(position=position, rotation=[0, 0, 0], scale=size)
        entity["mesh"].update(color=color, roughness=0.72, metallic=0.15, emissive=[0, 0, 0])
        entity["navigation_obstacle"] = collider
        if not collider:
            entity.pop("collider", None)
        entities.append(entity)
        return entity

    spawn = block("SpawnPoint", [0, 0.04, 14], [1, 1, 1], [0.2, 0.6, 0.8], False)
    spawn.pop("mesh")
    spawn["spawn_point"] = True
    for label, position, size in [
        ("norte", [0, 2, -46], [93, 4, 1]),
        ("sul", [0, 2, 46], [93, 4, 1]),
        ("oeste", [-46, 2, 0], [1, 4, 93]),
        ("leste", [46, 2, 0], [1, 4, 93]),
    ]:
        block("borda / " + label, position, size, [0.25, 0.3, 0.34])
        cap_position = [position[0], 4.03, position[2]]
        cap_size = [size[0], 0.12, size[2]]
        cap = block("borda / " + label + " / sinalização", cap_position, cap_size, [0.85, 0.54, 0.12], False)
        cap["mesh"]["emissive"] = [0.3, 0.12, 0.015]

    for index, (x, z, width) in enumerate([
        (-22, -24, 8), (-23, -2, 10), (-18, 20, 7), (25, 20, 9), (30, -5, 6), (7, 30, 8),
    ]):
        block(f"cobertura / {index + 1}", [x, 0.9, z], [width, 1.8, 1.2], [0.31, 0.35, 0.37])
        block(f"cobertura / {index + 1} / acabamento", [x, 1.84, z], [width + 0.1, 0.08, 1.3], [0.68, 0.47, 0.19], False)

    for index, (x, z) in enumerate([(-32, -32), (-32, 30), (32, -32), (32, 30)]):
        block(f"luminária / {index} / poste", [x, 3, z], [0.16, 6, 0.16], [0.13, 0.15, 0.18])
        panel = block(f"luminária / {index} / painel", [x, 5.9, z], [1.1, 0.16, 0.6], [0.7, 0.8, 0.9], False)
        panel["mesh"]["emissive"] = [6, 7, 8]
        light = block(f"luminária / {index} / luz", [x, 5.6, z], [1, 1, 1], [1, 1, 1], False)
        light.pop("mesh")
        light["lighting"] = dict(directional=False, color=[0.8, 0.9, 1], intensity=180000, range=30, shadows=True)

    soldier = next(e for e in entities if e["name"] == "Armed Soldier / Living")
    soldier_id = soldier["id"]
    soldier["body"] = "Character"
    soldier["transform"] = dict(position=[18, 0.97, -18], rotation=[0, 0, 0], scale=[0.55, 1.78, 0.55])
    soldier["collider"] = copy.deepcopy(player["collider"])
    soldier["character_controller"] = copy.deepcopy(player["character_controller"])
    soldier["living"] = dict(health=100, speed=2.6)
    soldier["navigation"] = dict(speed=2.6, patrol=[], patrol_index=0)
    soldier["class"] = dict(rust_type="tdark_sandbox::gameplay::soldier::Soldier", properties=dict(
        detection_range=65, attack_range=22, damage=10, fire_interval=0.65, respawn_remaining=0,
    ))
    rig = next(e for e in entities if e["name"] == "Soldier / animated rig")
    rig["transform"] = dict(position=[0, -0.5, 0], rotation=[0, 0, 0], scale=[1 / 0.55, 1 / 1.78, 1 / 0.55])
    rig["animator"].update(clip=1, duration_seconds=3, once=False, restart=0)
    collision = next(e for e in entities if e["name"] in ("Soldier / collision", "Soldier / collider moved to Living"))
    collision.pop("collider", None)
    collision["name"] = "Soldier / collider moved to Living"
    collision["transform"] = dict(position=[0, 0, 0], rotation=[0, 0, 0], scale=[1, 1, 1])
    for name in ["Soldier / tracer", "Soldier / muzzle flash"]:
        previous = next((e for e in entities if e["name"] == name and e.get("parent") == soldier_id), None)
        if previous:
            continue
        effect = copy.deepcopy(floor)
        effect.update(id=next_id, name=name, parent=soldier_id, enabled=False, navigation_obstacle=False)
        next_id += 1
        effect.pop("collider", None)
        effect["transform"] = dict(position=[0, 0.5, 1.2], rotation=[0, 0, 0], scale=[0.07, 0.04, 0.07])
        effect["mesh"].update(color=[1, 0.6, 0.15], emissive=[14, 5, 0.4])
        entities.append(effect)
    save(path, scene)
    prefab_entities = [copy.deepcopy(e) for e in entities if e["id"] == soldier_id or e.get("parent") in (soldier_id, rig["id"])]
    prefab_entities[0]["transform"]["position"] = [0, 0.97, 0]
    prefab_entities[0].pop("prefab", None)
    save(ROOT / "Assets/Prefabs/Characters/ArmedSoldier.prefab.json", dict(version=1, root=soldier_id, entities=prefab_entities))
    project_path = ROOT / "project.json"
    project = json.loads(project_path.read_text(encoding="utf-8"))
    if not any(c["rust_type"] == soldier["class"]["rust_type"] for c in project["classes"]):
        project["classes"].append(dict(rust_type=soldier["class"]["rust_type"], base="tdark_core::scene::Living",
                                     source="src/gameplay/soldier.rs", description="Soldado armado com perseguição, linha de visão, tiro, recarga e reaparecimento."))
    save(project_path, project)
    print("Arena 96 x 96 m, quatro bordas, SpawnPoint e soldado armado atualizados.")


if __name__ == "__main__":
    main()
