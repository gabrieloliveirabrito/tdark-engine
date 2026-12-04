"""Render an isolated asset review with Blender; this is not an engine screenshot."""
from pathlib import Path
import math
import sys

import bpy
from mathutils import Vector


def main():
    source, destination = (Path(value).resolve() for value in sys.argv[sys.argv.index("--") + 1:])
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=str(source))
    meshes = [item for item in bpy.context.scene.objects if item.type == "MESH"]
    bounds = [item.matrix_world @ Vector(corner) for item in meshes for corner in item.bound_box]
    minimum = Vector(tuple(min(point[axis] for point in bounds) for axis in range(3)))
    maximum = Vector(tuple(max(point[axis] for point in bounds) for axis in range(3)))
    center = (minimum + maximum) / 2
    size = maximum - minimum
    radius = max(size) * 1.2
    bpy.ops.object.camera_add(location=center + Vector((radius * .7, -radius * 1.5, radius * .2)))
    camera = bpy.context.object
    camera.rotation_euler = (center - camera.location).to_track_quat("-Z", "Y").to_euler()
    camera.data.type = "ORTHO"
    camera.data.ortho_scale = max(size) * 1.25
    bpy.context.scene.camera = camera
    for position, energy, diameter in [((2, -3, 4), 700, 4), ((-3, -1, 2), 350, 3), ((0, 3, 3), 900, 2)]:
        bpy.ops.object.light_add(type="AREA", location=center + Vector(position) * max(size))
        light = bpy.context.object
        light.data.energy = energy * max(size) ** 2
        light.data.shape = "DISK"
        light.data.size = diameter * max(size)
        light.rotation_euler = (center - light.location).to_track_quat("-Z", "Y").to_euler()
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.samples = 48
    scene.cycles.use_denoising = True
    scene.render.resolution_x = 640
    scene.render.resolution_y = 800
    scene.render.resolution_percentage = 100
    scene.world = bpy.data.worlds.new("Review studio")
    scene.world.use_nodes = True
    scene.world.node_tree.nodes["Background"].inputs["Color"].default_value = (.08, .09, .11, 1)
    scene.world.node_tree.nodes["Background"].inputs["Strength"].default_value = .4
    scene.render.image_settings.file_format = "PNG"
    destination.parent.mkdir(parents=True, exist_ok=True)
    scene.render.filepath = str(destination)
    bpy.ops.render.render(write_still=True)
    print(f"Review only: {source.name}; dimensions {list(size)}; saved {destination}")


if __name__ == "__main__":
    main()
