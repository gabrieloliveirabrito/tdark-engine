"""Import the supplied grass pack without simplification (run with Blender Python)."""
from pathlib import Path
import hashlib
import json
import shutil
import sys
import urllib.request

import bpy
from mathutils import Matrix, Vector


def main():
    source = Path(sys.argv[sys.argv.index("--") + 1])
    project = Path(__file__).resolve().parents[1]
    output = project / "Assets/Models/Vegetation/GrassPack"
    output.mkdir(parents=True, exist_ok=True)
    textures = output / "textures"
    textures.mkdir(exist_ok=True)
    metadata = json.load(urllib.request.urlopen("https://api.sketchfab.com/v3/models/422f42f618d342c6958b02613dc57403"))
    bpy.ops.object.select_all(action="SELECT")
    bpy.ops.object.delete(use_global=False)
    bpy.ops.import_scene.fbx(filepath=str(source / "source/Grass.fbx"))
    plants = [o for o in bpy.context.scene.objects if o.type == "MESH" and o.name.startswith("Grass ")]
    if len(plants) != 15:
        raise ValueError(f"Expected 15 grass variants, found {len(plants)}")
    for obj in list(bpy.context.scene.objects):
        if obj not in plants:
            bpy.data.objects.remove(obj, do_unlink=True)
    for path in (source / "textures").glob("Grass*.png"):
        shutil.copy2(path, textures / path.name)
    materials = {}
    for tall in (False, True):
        prefix = "Grass_tall_card" if tall else "Grass_cards"
        material = bpy.data.materials.new("GrassTall" if tall else "GrassSmall")
        material.use_nodes = True
        material.surface_render_method = "DITHERED"
        material.use_backface_culling = False
        nodes = material.node_tree.nodes
        links = material.node_tree.links
        bsdf = nodes.get("Principled BSDF")
        bsdf.inputs["Metallic"].default_value = 0
        for suffix, socket, linear in [("RGBA", "Base Color", False), ("Roughness", "Roughness", True)]:
            image = bpy.data.images.load(str(textures / f"{prefix}_{suffix}.png"))
            if linear:
                image.colorspace_settings.name = "Non-Color"
            node = nodes.new("ShaderNodeTexImage")
            node.image = image
            links.new(node.outputs["Color"], bsdf.inputs[socket])
            if suffix == "RGBA":
                links.new(node.outputs["Alpha"], bsdf.inputs["Alpha"])
        normal = nodes.new("ShaderNodeTexImage")
        normal.image = bpy.data.images.load(str(textures / f"{prefix}_Normal.png"))
        normal.image.colorspace_settings.name = "Non-Color"
        normal_map = nodes.new("ShaderNodeNormalMap")
        links.new(normal.outputs["Color"], normal_map.inputs["Color"])
        links.new(normal_map.outputs["Normal"], bsdf.inputs["Normal"])
        materials[tall] = material
    dimensions = {}
    for obj in plants:
        mesh = obj.data
        for vertex in mesh.vertices:
            vertex.co = obj.matrix_world @ vertex.co
        minimum = Vector(tuple(min(v.co[i] for v in mesh.vertices) for i in range(3)))
        maximum = Vector(tuple(max(v.co[i] for v in mesh.vertices) for i in range(3)))
        pivot = Vector(((minimum.x + maximum.x) / 2, (minimum.y + maximum.y) / 2, minimum.z))
        for vertex in mesh.vertices:
            vertex.co -= pivot
        obj.matrix_world = Matrix.Identity(4)
        dimensions[obj.name] = maximum.z - minimum.z
        # COLOR_0 is grayscale AO. TEXCOORD_1 carries authored wind weight.
        colors = mesh.color_attributes.active_color
        original_colors = [list(value.color) for value in colors.data] if colors else []
        wind = mesh.uv_layers.new(name="WindWeight")
        for polygon in mesh.polygons:
            for loop in polygon.loop_indices:
                index = mesh.loops[loop].vertex_index if colors and colors.domain == "POINT" else loop
                color = original_colors[index] if colors else [1, 1, 1, 1]
                wind.data[loop].uv = (color[1], 0)
                if colors:
                    colors.data[index].color = (color[0], color[0], color[0], 1)
        mesh.materials.clear()
        mesh.materials.append(materials["tall" in obj.name])
    bpy.ops.export_scene.gltf(filepath=str(output / "Grass.gltf"), export_format="GLTF_SEPARATE",
                              export_animations=False, export_cameras=False,
                              export_texcoords=True, export_normals=True, export_tangents=True,
                              export_vertex_color="ACTIVE", export_image_format="AUTO",
                              export_texture_dir="textures")
    gltf_path = output / "Grass.gltf"
    document = json.loads(gltf_path.read_text(encoding="utf-8"))
    for material in document["materials"]:
        material.update(alphaMode="MASK", alphaCutoff=0.5, doubleSided=True)
    species = []
    for index, mesh in enumerate(document["meshes"]):
        name = mesh["name"]
        tall = "tall" in name
        species.append(dict(name=name, asset="Models/Vegetation/GrassPack/Grass.gltf", mesh=index,
                            material=mesh["primitives"][0]["material"],
                            height=dimensions.get(name, 1 if tall else .45),
                            fade=[70, 90] if tall else [45, 60],
                            weight=.3 if tall else 1))
    gltf_path.write_text(json.dumps(document, indent=2) + "\n", encoding="utf-8")
    (output / "catalog.json").write_text(json.dumps(species, indent=2) + "\n", encoding="utf-8")
    provenance = dict(source=metadata["viewerUrl"], author=metadata["user"]["displayName"],
                      license_url=metadata["license"]["url"], license="CC-BY-4.0",
                      modifications="Recenter pivots; preserve geometry; reconstruct PBR and alpha masks; AO in COLOR_0 and wind in TEXCOORD_1.",
                      source_sha256=hashlib.sha256((source / "source/Grass.fbx").read_bytes()).hexdigest(),
                      files={p.relative_to(output).as_posix(): hashlib.sha256(p.read_bytes()).hexdigest()
                             for p in output.rglob("*") if p.is_file() and p.name != "provenance.json"})
    (output / "provenance.json").write_text(json.dumps(provenance, indent=2) + "\n", encoding="utf-8")
    (output / "LICENSE.txt").write_text(f'{metadata["name"]} by {provenance["author"]}\n{provenance["source"]}\nCC BY 4.0\n{provenance["license_url"]}\n{provenance["modifications"]}\n', encoding="utf-8")
    print(f"Prepared {len(species)} variants: {gltf_path}")


if __name__ == "__main__":
    main()
