"""Import the original CC0 M4A1 in Blender and export its PBR materials as glTF.

Run with Blender --background --python this_file -- path/to/m4a1.zip output_dir.
The model is not decimated. Normal, metallic and roughness maps stay separate
inputs; Blender's glTF exporter packs the metallic/roughness texture as needed.
"""
import hashlib
import json
from pathlib import Path
import sys
import zipfile

import bpy


def main():
    archive, output = (Path(value).resolve() for value in sys.argv[sys.argv.index("--") + 1:])
    output.mkdir(parents=True, exist_ok=True)
    original = output / "source"
    with zipfile.ZipFile(archive) as bundle:
        for item in bundle.infolist():
            relative = Path(item.filename)
            if item.is_dir():
                continue
            if relative.is_absolute() or ".." in relative.parts:
                raise RuntimeError("Unsafe archive path")
            target = original / relative
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(bundle.read(item))
    bpy.ops.wm.read_factory_settings(use_empty=True)
    source = original / "M4A1"
    bpy.ops.import_scene.fbx(filepath=str(source / "M4A1.fbx"))
    material = bpy.data.materials.new("M4A1 / original PBR")
    material.use_nodes = True
    shader = material.node_tree.nodes.get("Principled BSDF")
    for suffix, socket, color in [
        ("Base_Color", "Base Color", True),
        ("Metallic", "Metallic", False),
        ("Roughness", "Roughness", False),
        ("Normal", "Normal", False),
    ]:
        texture = material.node_tree.nodes.new("ShaderNodeTexImage")
        texture.image = bpy.data.images.load(str(source / f"M4A1_{suffix}.png"))
        if not color:
            texture.image.colorspace_settings.name = "Non-Color"
        result = texture.outputs["Color"]
        if suffix == "Normal":
            normal = material.node_tree.nodes.new("ShaderNodeNormalMap")
            material.node_tree.links.new(result, normal.inputs["Color"])
            result = normal.outputs["Normal"]
        material.node_tree.links.new(result, shader.inputs[socket])
    meshes = [item for item in bpy.context.scene.objects if item.type == "MESH"]
    for item in meshes:
        item.data.materials.clear()
        item.data.materials.append(material)
    bpy.ops.export_scene.gltf(filepath=str(output / "M4A1.glb"), export_format="GLB")
    report = {
        "source": "https://opengameart.org/content/m4a1-assault-rifle",
        "author": "nisu / 3DModelsCC0",
        "license": "CC0-1.0",
        "archive_sha256": hashlib.sha256(archive.read_bytes()).hexdigest(),
        "modifications": "FBX converted to glTF; original PBR maps connected; no mesh simplification.",
        "meshes": [{"name": item.name, "dimensions_blender": list(item.dimensions), "vertices": len(item.data.vertices), "polygons": len(item.data.polygons)} for item in meshes],
        "glb_sha256": hashlib.sha256((output / "M4A1.glb").read_bytes()).hexdigest(),
    }
    (output / "provenance.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()
