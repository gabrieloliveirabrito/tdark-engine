"""Create a grip-centred variant of the original M4A1 without changing geometry.

Blender --background --python-exit-code 1 --python this_file -- project_directory
"""
from pathlib import Path
import json
import math
import sys

import bpy
from mathutils import Vector


def main():
    project = Path(sys.argv[sys.argv.index("--") + 1]).resolve()
    folder = project / "Assets/Models/Weapons/M4A1"
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=str(folder / "M4A1.glb"))
    trigger = next(item for item in bpy.context.scene.objects if item.name == "Trigger")
    anchor = sum((trigger.matrix_world @ Vector(corner) for corner in trigger.bound_box), Vector()) / 8
    anchor.z -= .025
    anchor.y -= .005
    roots = [item for item in bpy.context.scene.objects if item.parent is None]
    pivot = bpy.data.objects.new("M4A1 / grip origin", None)
    bpy.context.collection.objects.link(pivot)
    for item in roots:
        matrix = item.matrix_world.copy()
        matrix.translation -= anchor
        item.parent = pivot
        item.matrix_world = matrix
    # Ara's WeaponR socket expects the muzzle in local +Z; the original points -Z.
    pivot.rotation_euler.z = math.pi
    bpy.ops.export_scene.gltf(filepath=str(folder / "M4A1-grip.glb"), export_format="GLB")
    report = {"source": "M4A1.glb", "anchor_blender_metres": list(anchor), "rotation_y_gltf_degrees": 180,
              "modifications": "Grip-centred transform variant only. Original mesh and PBR maps preserved."}
    (folder / "grip.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(report))


if __name__ == "__main__":
    main()
