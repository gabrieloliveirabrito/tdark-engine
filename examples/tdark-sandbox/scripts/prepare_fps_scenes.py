"""Author FPS training and a controlled off-camera reflection scene."""
import copy
import argparse
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def compact(value):
    if isinstance(value, dict):
        return {key: compact(item) for key, item in value.items() if item is not None}
    if isinstance(value, list):
        return [compact(item) for item in value]
    return value


def main(replace=False):
    original = json.loads((ROOT / "Assets/Scenes/sandbox.json").read_text(encoding="utf-8"))
    template = next(e for e in original["entities"] if e.get("name") == "Cubo")
    player_template = next(e for e in original["entities"] if e.get("player_input"))

    def primitive(identifier, name, position, size, color, metallic=0., roughness=.5):
        entity = copy.deepcopy(template)
        entity.update(id=identifier, name=name, parent=None, class_=None)
        entity.pop("class_", None)
        entity.pop("class", None)
        entity["transform"].update(position=position, rotation=[0., 0., 0.], scale=size)
        entity["mesh"].update(primitive="Cube", color=color, metallic=metallic, roughness=roughness, emissive=[0., 0., 0.])
        return entity

    def empty(identifier, name, position, size=(1., 1., 1.), parent=None):
        entity = primitive(identifier, name, position, list(size), [1., 1., 1.])
        entity.update(mesh=None, collider=None, rigid_body=None, parent=parent)
        return entity

    def model(identifier, name, path, position, scale=(1., 1., 1.), parent=None):
        entity = empty(identifier, name, position, scale, parent)
        entity["gltf_asset"] = path
        return entity

    def player():
        entity = copy.deepcopy(player_template)
        entity.update(id=5000, name="Jogador FPS", mesh=None, parent=None)
        entity["transform"].update(position=[0., 1., 4.], rotation=[0., 0., 0.], scale=[.65, 1.8, .65])
        entity["camera"].update(mode="First", initial_third_person=False, fov=70.)
        entity["audio"]["path"] = "step.wav"
        return entity

    def text(identifier, name, value, anchor, margin, size=16.):
        entity = empty(identifier, name, [0., 0., 0.])
        entity["ui_text"] = dict(text=value, anchor=anchor, margin=margin, font_size=size, color=[.93, .97, 1., 1.])
        return entity

    def scene(name, entities, automatic=False):
        return compact(dict(version=1, name=name,
            environment=dict(minutes=720., automatic=automatic, day_seconds=240., paused=False),
            terrain=dict(size=32, revision=0), entities=entities, warnings=[]))

    entities = [player(), primitive(5005, "Piso · concreto grafite", [0., -.02, 0.], [31., .05, 31.], [.15, .17, .19], .08, .65)]
    entities += [primitive(5006, "Parede de fundo", [0., 2., -14.], [24., 4., .3], [.24, .27, .3]),
                 primitive(5007, "Parede lateral", [-10., 2., -4.], [.3, 4., 20.], [.21, .24, .26])]
    entities.append(empty(5001, "FPS / scale compensation", [0., .65 / 1.8, 0.], (1 / .65, 1 / 1.8, 1 / .65), 5000))
    entities.append(empty(5002, "FPS / aim rig", [0., 0., 0.], parent=5001))
    weapon = model(5003, "Rifle 7.62 · Poly Haven CC0",
        "polyhaven/bolt_action_rifle_7_62/bolt_action_rifle_7_62_2k.gltf", [.22, -.22, -.62], parent=5002)
    weapon["transform"]["rotation"] = [0., 90., 0.]
    weapon["class"] = dict(rust_type="tdark_sandbox::gameplay::fps::Rifle", properties=dict(ammo=5, capacity=5, reserve=40, damage=50.))
    entities.append(weapon)
    tracer = primitive(5004, "FPS / tracer", [0., 1., 0.], [.01, .01, 1.], [.2, .7, 1.])
    tracer.update(enabled=False, collider=None, rigid_body=None)
    tracer["mesh"]["emissive"] = [1., 4., 10.]
    entities.append(tracer)
    entities.append(text(5010, "FPS / HUD", "TDARK / CAMPO DE TREINO", "TopLeft", [18., 42.]))
    entities.append(text(5011, "FPS / mira", "+", "Center", [0., 0.], 25.))
    for index, (x, z) in enumerate([(-3.2, -7.), (0., -9.), (3.5, -11.)]):
        identifier = 5100 + index * 10
        target = empty(identifier, "Alvo " + str(index + 1), [x, 1.35, z], [1.1, 2.2, 1.1])
        target.update(living=dict(health=100., speed=0.), collider=copy.deepcopy(template["collider"]), body="Fixed")
        target["class"] = dict(rust_type="tdark_sandbox::gameplay::fps::Target", properties=dict(respawn_remaining=0.))
        entities.append(target)
        entities.append(model(identifier + 1, "Flight Helmet · alvo CC0", "flight-helmet/FlightHelmet.gltf",
            [0., (.28 - 1.35) / 2.2, 0.], [3 / 1.1, 3 / 2.2, 3 / 1.1], identifier))
        entities.append(primitive(identifier + 2, "Pedestal de aço", [x, .14, z], [2., .28, 2.], [.23, .27, .32], .85, .22))
    for index, (x, z) in enumerate([(-5., -3.), (4.5, -4.), (5., -5.)]):
        entities.append(model(5200 + index, "Ammo Box · Poly Haven CC0", "polyhaven/ammo_box/ammo_box_2k.gltf", [x, .04, z], [3., 3., 3.]))
    entities.append(primitive(5300, "Painel de reflexos · aço polido", [6., 1.7, -5.], [.08, 3.4, 5.], [.95, .96, .98], 1., .035))
    lamps = []
    for index, (x, z) in enumerate([(-6., -2.), (6., -2.), (0., -12.)]):
        identifier = 5400 + index * 10
        prefix = "Iluminação noturna / " + str(index + 1)
        lamps.append(primitive(identifier, prefix + " / suporte", [x, 2.4, z], [.1, 4.8, .1], [.1, .12, .15], .8, .3))
        panel = primitive(identifier + 1, prefix + " / painel", [x, 4.65, z], [.9, .12, .55], [.8, .85, 1.], .2, .3)
        panel["mesh"]["emissive"] = [12., 10., 7.]
        lamps.append(panel)
        light = empty(identifier + 2, prefix + " / luz", [x, 4.4, z])
        light["lighting"] = dict(directional=False, color=[1., .88, .72], intensity=40000., range=20., shadows=True)
        lamps.append(light)
    entities.extend(lamps)
    fps_path = ROOT / "Assets/Scenes/fps.json"
    fps_scene = scene("TDark / Campo de treino FPS", entities, True)
    if fps_path.exists() and not replace:
        fps_scene = json.loads(fps_path.read_text(encoding="utf-8"))
        old_lamps = {entity["name"]: entity for entity in fps_scene["entities"] if entity["name"].startswith("Iluminação noturna / ")}
        existing = [entity for entity in fps_scene["entities"] if not entity["name"].startswith("Iluminação noturna / ")]
        next_id = max(entity["id"] for entity in fps_scene["entities"]) + 1
        for lamp in lamps:
            if lamp["name"] in old_lamps:
                lamp["id"] = old_lamps[lamp["name"]]["id"]
            else:
                lamp["id"] = next_id
                next_id += 1
        fps_scene["entities"] = existing + lamps
    fps_path.write_text(json.dumps(compact(fps_scene), ensure_ascii=False, indent=2) + "\n", encoding="utf-8")

    mirror = [player(), primitive(6001, "Piso do laboratório", [0., -.02, 0.], [31., .05, 31.], [.12, .14, .16], .1, .5)]
    mirror.append(primitive(6002, "Espelho · superfície metálica", [0., 2., 0.], [6., 4., .08], [.98, .98, .98], 1., .02))
    for identifier, position, scale in [
        (6003, [-3.12, 2., 0.], [.2, 4.25, .25]), (6004, [3.12, 2., 0.], [.2, 4.25, .25]),
        (6005, [0., 4.12, 0.], [6.45, .2, .25]), (6006, [0., -.02, 0.], [6.45, .2, .25]),
    ]:
        mirror.append(primitive(identifier, "Moldura do espelho", position, scale, [.04, .05, .06], .7, .25))
    mirror.append(model(6010, "FORA DA CÂMERA / Flight Helmet", "flight-helmet/FlightHelmet.gltf", [1.1, .15, 5.8], [3., 3., 3.]))
    marker = primitive(6011, "FORA DA CÂMERA / marcador vermelho", [-1.35, 1.8, 5.3], [.24, 1.4, .24], [.9, .03, .02])
    marker["mesh"]["emissive"] = [3., .02, .01]
    mirror.append(marker)
    reflection_path = ROOT / "Assets/Scenes/reflections.json"
    if not reflection_path.exists() or replace:
        reflection_path.write_text(json.dumps(scene("RT / Reflexos de objetos fora da câmera", mirror), ensure_ascii=False, indent=2) + "\n", encoding="utf-8")

    project_file = ROOT / "project.json"
    project = json.loads(project_file.read_text(encoding="utf-8"))
    project.setdefault("name", "TDark Sandbox")
    project.setdefault("entry_scene", "Assets/Scenes/fps.json")
    project["actions"].setdefault("Fire", "MouseLeft")
    project["actions"].setdefault("Reload", "R")
    if "auto_exposure" not in project["modules"]:
        project["modules"].append("auto_exposure")
    project_file.write_text(json.dumps(project, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print("FPS and off-camera reflection scenes written")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--replace", action="store_true", help="Recriar as cenas completas; descarta edições salvas nelas")
    main(parser.parse_args().replace)
