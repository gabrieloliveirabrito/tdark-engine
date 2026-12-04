"""Build a separate PBR showcase without changing the physics regression scene."""

import copy
import json
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]


def main():
    scene = json.loads((ROOT / "Assets/Scenes/sandbox.json").read_text(encoding="utf-8"))
    template = copy.deepcopy(scene["entities"][2])

    def primitive(identifier, name, position, size, color, metallic=0., roughness=.45):
        entity = copy.deepcopy(template)
        entity.update(id=identifier, name=name)
        entity["transform"].update(position=position, scale=size, rotation=[0., 0., 0.])
        entity["mesh"].update(color=color, metallic=metallic, roughness=roughness)
        return entity

    spawn, player = copy.deepcopy(scene["entities"][:2])
    spawn["transform"]["position"] = [0., .1, 6.]
    player["transform"]["position"] = [0., 1., 6.]
    player["audio"]["path"] = "step.wav"
    objects = [spawn, player]
    objects.append(primitive(2001, "Piso de exposição · grafite", [0., -.015, 0.],
                             [30., .05, 30.], [.055, .065, .085], .15, .32))
    objects.append(primitive(2002, "Pedestal · cerâmica", [0., .5, 0.],
                             [2.8, 1., 2.8], [.13, .15, .18], .1, .2))
    objects.append(primitive(2003, "Base · alumínio escovado", [0., 1.025, 0.],
                             [2.9, .05, 2.9], [.45, .5, .57], .95, .28))
    model = primitive(2004, "Flight Helmet · modelo PBR original CC0", [0., 1.05, 0.],
                      [4., 4., 4.], [1., 1., 1.])
    model.update(mesh=None, collider=None, gltf_asset="flight-helmet/FlightHelmet.gltf")
    objects.append(model)
    scene.update(name="Galeria PBR · Flight Helmet", entities=objects, warnings=[])
    destination = ROOT / "Assets/Scenes/showcase.json"
    destination.write_text(json.dumps(scene, indent=2) + "\n", encoding="utf-8")
    print(destination)


if __name__ == "__main__":
    main()
