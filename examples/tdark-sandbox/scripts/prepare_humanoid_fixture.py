"""Prepare one CC0 Kenney regression asset from the official downloaded ZIP.

Assign the pack's adventurer skin to its walk GLB, preserving rig and motion.
No account, conversion service, or proprietary file converter is involved.
"""
from pathlib import Path
import copy
import argparse
import hashlib
import json
import struct
import zipfile

ROOT = Path(__file__).resolve().parents[1]
DESTINATION = ROOT / "Assets/kenney"
SOURCE = "https://kenney.nl/assets/animated-characters-protagonists"


def prepare(archive):
    with zipfile.ZipFile(archive) as package:
        original = package.read("Animations/GLB format/walk.glb")
        skin = package.read("Skins/adventurer.png")
        license_text = package.read("License.txt")
    magic, version, total = struct.unpack_from("<III", original)
    assert (magic, version, total) == (0x46546C67, 2, len(original))
    length, kind = struct.unpack_from("<II", original, 12)
    assert kind == 0x4E4F534A
    document = json.loads(original[20:20 + length])
    assert document["skins"] and len(document["animations"]) >= 2
    assert all("TEXCOORD_0" in primitive["attributes"]
               for mesh in document["meshes"] for primitive in mesh["primitives"])
    document["images"] = [dict(uri="adventurer.png")]
    document["textures"] = [dict(source=0)]
    for material in document["materials"]:
        material["pbrMetallicRoughness"] = dict(baseColorTexture=dict(index=0),
                                               metallicFactor=0, roughnessFactor=1)
    # This fixture's mesh node has identity transforms. Normalize its measured
    # bind-pose height uniformly to the 1.8 m controller, preserving proportions.
    mesh_nodes = [node for node in document["nodes"] if "mesh" in node]
    assert all(not any(key in node for key in ("matrix", "translation", "rotation", "scale")) for node in mesh_nodes)
    position_bounds = [document["accessors"][primitive["attributes"]["POSITION"]]
                       for mesh in document["meshes"] for primitive in mesh["primitives"]]
    minimum_y = min(accessor["min"][1] for accessor in position_bounds)
    original_height = max(accessor["max"][1] for accessor in position_bounds) - minimum_y
    model_scale = 1.8 / original_height
    metadata = json.dumps(document, separators=(",", ":")).encode("utf-8")
    metadata += b" " * (-len(metadata) % 4)
    chunks = struct.pack("<II", len(metadata), kind) + metadata + original[20 + length:]
    modified = struct.pack("<III", magic, version, 12 + len(chunks)) + chunks
    DESTINATION.mkdir(parents=True, exist_ok=True)
    (DESTINATION / "walk-adventurer.glb").write_bytes(modified)
    (DESTINATION / "adventurer.png").write_bytes(skin)
    (DESTINATION / "License.txt").write_bytes(license_text)
    provenance = dict(source=SOURCE, license="CC0-1.0", pack="Animated Characters Protagonists 1.2",
                      downloaded="2026-12-03", archive_sha256=hashlib.sha256(archive.read_bytes()).hexdigest(),
                      original_glb_sha256=hashlib.sha256(original).hexdigest(),
                      modification="Assign the pack's adventurer.png to the original GLB material. Rig and animation buffers unchanged.",
                      scene_normalization=dict(original_height=original_height, target_height_metres=1.8, uniform_scale=model_scale),
                      files={"walk-adventurer.glb": hashlib.sha256(modified).hexdigest(),
                             "adventurer.png": hashlib.sha256(skin).hexdigest(),
                             "License.txt": hashlib.sha256(license_text).hexdigest()})
    (DESTINATION / "provenance.json").write_text(json.dumps(provenance, indent=2) + "\n", encoding="utf-8")
    scene_path = ROOT / "Assets/Scenes/humanoid.json"
    scene = json.loads((scene_path.with_name("sandbox.json")).read_text(encoding="utf-8"))
    player = next(e for e in scene["entities"] if e["name"] == "Living")
    rig = copy.deepcopy(player)
    rig["id"] = max(e["id"] for e in scene["entities"]) + 1
    rig.update(name="Kenney · Walk", parent=player["id"], mesh=None, collider=None, body="Fixed",
               camera=None, living=None, audio=None, audio_listener=False, footsteps=None,
               character_controller=None, player_input=None, rigid_body=None,
               gltf_asset="kenney/walk-adventurer.glb")
    rig["transform"] = dict(position=[0, -0.5 - minimum_y * model_scale / player["transform"]["scale"][1], 0], rotation=[0, 0, 0],
                            scale=[model_scale / value for value in player["transform"]["scale"]])
    clip_index = next(i for i, clip in enumerate(document["animations"]) if clip.get("name") == "Walk")
    duration = max(document["accessors"][sampler["input"]]["max"][0]
                   for sampler in document["animations"][clip_index]["samplers"])
    rig["animator"] = dict(asset=rig["gltf_asset"], clip=clip_index, speed=1,
                           duration_seconds=duration, foot_markers=[duration * 0.25, duration * 0.75])
    player["mesh"] = None
    player["living"]["speed"] = 1.5
    player["footsteps"]["animation_source"] = dict(id=rig["id"])
    scene["entities"].append(rig)
    scene["name"] = "Humanoide CC0 · animação e passos"
    scene_path.write_text(json.dumps(scene, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(json.dumps(dict(destination=str(DESTINATION), joints=len(document["skins"][0]["joints"]),
                          clips=[a.get("name") for a in document["animations"]], walk_duration=duration)))


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("archive", type=Path)
    prepare(parser.parse_args().archive.resolve())
