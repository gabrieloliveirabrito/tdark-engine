"""Convert the user's Sketchfab downloads with Blender; retain full geometry.

Blender --background --python prepare_sketchfab_fps.py -- DOWNLOADS PROJECT
The tactical mesh has no rig. We fit the existing project skeleton and transfer
its rifle motions; this is an authored derivative, not animation from Sketchfab.
"""
import hashlib
import json
import math
import struct
from pathlib import Path
import sys
import tempfile
import urllib.request
import zipfile

import bpy
from mathutils import Matrix, Quaternion, Vector


def unpack(path, destination):
    with zipfile.ZipFile(path) as archive:
        for item in archive.infolist():
            relative = Path(item.filename)
            if relative.is_absolute() or ".." in relative.parts:
                raise ValueError("Unsafe archive path")
        archive.extractall(destination)


def provenance(output, archive, uid, modifications):
    metadata = json.load(urllib.request.urlopen("https://api.sketchfab.com/v3/models/" + uid))
    report = dict(source=metadata["viewerUrl"], title=metadata["name"],
                  author=metadata["user"]["displayName"], author_url=metadata["user"]["profileUrl"],
                  license="CC-BY-4.0", license_url=metadata["license"]["url"],
                  archive_sha256=hashlib.sha256(archive.read_bytes()).hexdigest(), modifications=modifications,
                  output_sha256={file.name: hashlib.sha256(file.read_bytes()).hexdigest() for file in output.glob("*.glb")})
    (output / "provenance.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    (output / "LICENSE.txt").write_text(
        f'{report["title"]} by {report["author"]}\n{report["source"]}\n'
        f'Creative Commons Attribution 4.0\nhttps://creativecommons.org/licenses/by/4.0/\n'
        f'Modifications: {modifications}\n', encoding="utf-8")


def export(path):
    bpy.ops.export_scene.gltf(filepath=str(path), export_format="GLB", export_animations=True,
                              export_animation_mode="NLA_TRACKS", export_force_sampling=True,
                              export_anim_slide_to_zero=True, export_cameras=False)


def calibrate_socket(path):
    """Align the grip model's +Z muzzle with the authored forward firing pose."""
    blob = path.read_bytes()
    size = struct.unpack_from("<I", blob, 12)[0]
    document = json.loads(blob[20:20 + size])
    binary = blob[28 + size:]
    nodes = [dict(node) for node in document["nodes"]]
    animation = next(clip for clip in document["animations"] if clip["name"] == "Rifle fire (single)")
    for channel in animation["channels"]:
        field = channel["target"]["path"]
        if field not in ("translation", "rotation", "scale"):
            continue
        accessor = document["accessors"][animation["samplers"][channel["sampler"]]["output"]]
        view = document["bufferViews"][accessor["bufferView"]]
        count = {"VEC3": 3, "VEC4": 4}[accessor["type"]]
        nodes[channel["target"]["node"]][field] = struct.unpack_from("<" + "f" * count, binary,
            view.get("byteOffset", 0) + accessor.get("byteOffset", 0))
    parents = {child: index for index, node in enumerate(nodes) for child in node.get("children", [])}

    def world(index):
        node = nodes[index]
        q = node.get("rotation", [0, 0, 0, 1])
        local = Matrix.LocRotScale(Vector(node.get("translation", [0, 0, 0])),
            Quaternion((q[3], q[0], q[1], q[2])), Vector(node.get("scale", [1, 1, 1])))
        return world(parents[index]) @ local if index in parents else local

    index = next(index for index, node in enumerate(nodes) if node.get("name") == "WeaponR")
    correction = world(index).to_quaternion().inverted().to_euler("YXZ")
    report = dict(rotation_degrees=[math.degrees(value) for value in correction],
                  note="Grip offset calibrated so the M4 +Z muzzle faces character +Z in the rifle firing pose.")
    (path.parent / "socket-correction.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")


def weapon(downloads, project, scratch):
    archive = downloads / "m4-fps-weapon-animations-pack-v1.zip"
    folder = scratch / "m4"
    unpack(archive, folder)
    output = project / "Assets/Models/Weapons/M4Fps"
    output.mkdir(parents=True, exist_ok=True)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.fbx(filepath=str(folder / "source/M4.fbx"))
    scene = bpy.context.scene
    scene.render.fps = 30
    armature = next(obj for obj in scene.objects if obj.type == "ARMATURE")
    # FBX bone parenting uses parent inverses that are not glTF skin bindings.
    # Bind each rigid rifle part to its original bone before exporting the rig.
    armature.data.pose_position = "REST"
    bpy.context.view_layer.update()
    for obj in list(scene.objects):
        if obj.type != "MESH" or obj.parent_type != "BONE":
            continue
        bone = obj.parent_bone
        transform = armature.matrix_world.inverted() @ obj.matrix_world
        obj.data.transform(transform)
        obj.animation_data_clear()
        obj.parent = armature
        obj.parent_type = "OBJECT"
        obj.matrix_parent_inverse = Matrix.Identity(4)
        obj.matrix_basis = Matrix.Identity(4)
        group = obj.vertex_groups.new(name=bone)
        group.add(list(range(len(obj.data.vertices))), 1., "REPLACE")
        modifier = obj.modifiers.new("Rigid animated rifle part", "ARMATURE")
        modifier.object = armature
    armature.data.pose_position = "POSE"
    idle = next(action for action in bpy.data.actions if action.name == "Armature|Idle|BaseLayer")
    armature.animation_data.action = idle
    scene.frame_set(226)
    bpy.context.view_layer.update()
    camera = next(obj for obj in scene.objects if obj.type == "CAMERA")
    camera_pose = Matrix.LocRotScale(camera.matrix_world.translation,
                                    camera.matrix_world.to_quaternion(), Vector((1, 1, 1)))
    correction = Matrix.Rotation(math.pi / 2, 4, "X") @ camera_pose.inverted()
    wrapper = bpy.data.objects.new("FPS / camera-space origin", None)
    scene.collection.objects.link(wrapper)
    wrapper.matrix_world = correction
    for obj in list(scene.objects):
        if obj != wrapper and obj.parent is None:
            obj.parent = wrapper
    for material in bpy.data.materials:
        material.use_nodes = True
        nodes = material.node_tree.nodes
        shader = nodes.get("Principled BSDF")
        base = material.name.removesuffix("_D")
        for suffix, socket in [("D", "Base Color"), ("N", "Normal")]:
            file = next((file for file in (folder / "textures").glob(base + "_" + suffix + ".*") if file.is_file()), None)
            if file is None:
                continue
            texture = nodes.new("ShaderNodeTexImage")
            texture.image = bpy.data.images.load(str(file), check_existing=True)
            result = texture.outputs["Color"]
            if suffix == "N":
                texture.image.colorspace_settings.name = "Non-Color"
                normal = nodes.new("ShaderNodeNormalMap")
                material.node_tree.links.new(result, normal.inputs["Color"])
                result = normal.outputs["Normal"]
            material.node_tree.links.new(result, shader.inputs[socket])
        shader.inputs["Roughness"].default_value = 0.55 if base in ("Hand", "Glove") else 0.32
        shader.inputs["Metallic"].default_value = 0.65 if base in ("M4", "Bullet5_56x45mm") else 0.
    # Matching NLA track names merge armature and magazine/bullet tracks into one clip.
    for obj in list(scene.objects):
        if obj.type == "CAMERA":
            bpy.data.objects.remove(obj, do_unlink=True)
            continue
        actions = [action for action in bpy.data.actions if action.name.startswith(obj.name + "|")]
        if not actions:
            continue
        obj.animation_data_create()
        obj.animation_data.action = None
        for track in list(obj.animation_data.nla_tracks):
            obj.animation_data.nla_tracks.remove(track)
        for action in actions:
            name = action.name.split("|")[1]
            track = obj.animation_data.nla_tracks.new()
            track.name = name
            strip = track.strips.new(name, int(action.frame_range[0]), action)
            strip.action_frame_start = action.frame_range[0]
            strip.action_frame_end = action.frame_range[1]
    export(output / "M4Fps.glb")
    provenance(output, archive, "662fc74dda2646cfb48fc610705768ef",
               "FBX converted to GLB with original hands, rifle and animations; camera-space origin; PBR materials connected. No decimation.")


def soldier(downloads, project, scratch):
    archive = downloads / "modern-tactical-soldier.zip"
    folder = scratch / "soldier"
    unpack(archive, folder)
    output = project / "Assets/Models/Characters/TacticalSoldier"
    output.mkdir(parents=True, exist_ok=True)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.scene.render.fps = 30
    bpy.ops.import_scene.gltf(filepath=str(project / "Assets/Models/Characters/Soldier/Soldier-optimized.glb"))
    source = next(obj for obj in bpy.context.scene.objects if obj.type == "ARMATURE")
    source.name = "Motion source"
    actions = {action.name: action for action in bpy.data.actions}
    donors = [obj for obj in bpy.context.scene.objects if obj.type == "MESH"]
    before = set(bpy.context.scene.objects)
    bpy.ops.import_scene.gltf(filepath=str(folder / "source/TacticalSoldier.glb"))
    mesh = next(obj for obj in bpy.context.scene.objects if obj not in before and obj.type == "MESH")
    mesh.name = "Modern Tactical Soldier / original mesh"
    mesh.matrix_world = Matrix.Rotation(-math.pi / 2, 4, "Z") @ mesh.matrix_world
    mesh.scale *= 1.82 / mesh.dimensions.z
    bpy.context.view_layer.update()
    bottom = min((mesh.matrix_world @ Vector(corner)).z for corner in mesh.bound_box)
    mesh.location.z -= bottom
    bpy.ops.object.select_all(action="DESELECT")
    mesh.select_set(True)
    bpy.context.view_layer.objects.active = mesh
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)

    target = source.copy()
    target.data = source.data.copy()
    target.name = "Tactical Soldier / fitted rifle skeleton"
    target.animation_data_clear()
    bpy.context.scene.collection.objects.link(target)
    original_rest = {bone.name: bone.matrix_local.copy() for bone in source.data.bones}
    bpy.ops.object.select_all(action="DESELECT")
    target.select_set(True)
    bpy.context.view_layer.objects.active = target
    bpy.ops.object.mode_set(mode="EDIT")
    bones = target.data.edit_bones
    for side, sign in [("Left", 1), ("Right", -1)]:
        shoulder = Vector((sign * 0.255, -0.015, 1.43))
        elbow = Vector((sign * 0.385, -0.02, 1.16))
        wrist = Vector((sign * 0.44, -0.06, 0.89))
        palm = Vector((sign * 0.44, -0.085, 0.79))
        old_hand = bones[side + "Hand"].matrix.copy()
        bones[side + "Shoulder"].tail = shoulder
        bones[side + "Arm"].head, bones[side + "Arm"].tail = shoulder, elbow
        bones[side + "ForeArm"].head, bones[side + "ForeArm"].tail = elbow, wrist
        bones[side + "Hand"].head, bones[side + "Hand"].tail = wrist, palm
        hand_delta = bones[side + "Hand"].matrix @ old_hand.inverted()
        for bone in bones:
            if bone.name.startswith(side + "Hand") and bone.name != side + "Hand" or (side == "Right" and bone.name == "WeaponR"):
                bone.transform(hand_delta)
        hip = Vector((sign * 0.13, 0.015, 0.94))
        knee = Vector((sign * 0.24, -0.055, 0.51))
        ankle = Vector((sign * 0.31, 0.01, 0.12))
        toe = Vector((sign * 0.32, -0.16, 0.07))
        bones[side + "UpLeg"].head, bones[side + "UpLeg"].tail = hip, knee
        bones[side + "Leg"].head, bones[side + "Leg"].tail = knee, ankle
        bones[side + "Foot"].head, bones[side + "Foot"].tail = ankle, toe
        bones[side + "ToeBase"].head = toe
        bones[side + "ToeBase"].tail = toe + Vector((0, -0.08, -0.02))
    deform = {"Hips", "Spine", "Spine1", "Spine2", "Neck", "Head"}
    deform.update(side + part for side in ("Left", "Right") for part in ("Shoulder", "Arm", "ForeArm", "Hand", "UpLeg", "Leg", "Foot", "ToeBase"))
    for bone in bones:
        bone.use_deform = bone.name in deform
    bpy.ops.object.mode_set(mode="OBJECT")
    target.data.pose_position = "REST"
    source.animation_data.action = None
    for bone in source.pose.bones:
        bone.matrix = target.data.bones[bone.name].matrix_local
        bpy.context.view_layer.update()
    # Transfer barycentric weights from the existing high-detail humanoid posed
    # into the fitted rest stance. This also skins disconnected armour pieces.
    donor = donors[0]
    depsgraph = bpy.context.evaluated_depsgraph_get()
    transfer_source = donor.copy()
    transfer_source.data = bpy.data.meshes.new_from_object(donor.evaluated_get(depsgraph),
        preserve_all_data_layers=True, depsgraph=depsgraph)
    transfer_source.modifiers.clear()
    transfer_source.parent = None
    bpy.context.scene.collection.objects.link(transfer_source)
    for group in donor.vertex_groups:
        mesh.vertex_groups.new(name=group.name)
    bpy.ops.object.select_all(action="DESELECT")
    mesh.select_set(True)
    bpy.context.view_layer.objects.active = mesh
    transfer = mesh.modifiers.new("Anatomical weights from fitted humanoid", "DATA_TRANSFER")
    transfer.object = transfer_source
    transfer.use_vert_data = True
    transfer.data_types_verts = {"VGROUP_WEIGHTS"}
    transfer.vert_mapping = "POLYINTERP_NEAREST"
    bpy.ops.object.modifier_apply(modifier=transfer.name)
    head_group = mesh.vertex_groups.get("Head")
    chest_group = mesh.vertex_groups.get("Spine2")
    for vertex in mesh.data.vertices:
        # Rigid protective gear must not follow transferred facial expressions.
        rigid = head_group if vertex.co.z > 1.5 and vertex.co.y < 0.12 else (
            chest_group if vertex.co.y > 0.12 and vertex.co.z > 0.95 else None)
        if rigid is not None:
            for group in vertex.groups[:]:
                mesh.vertex_groups[group.group].remove([vertex.index])
            rigid.add([vertex.index], 1., "REPLACE")
    mesh.parent = target
    skin = mesh.modifiers.new("Fitted tactical skeleton", "ARMATURE")
    skin.object = target
    # Retain all transferred finger/face groups as deforming joints.
    for bone in target.data.bones:
        bone.use_deform = bone.name != "WeaponR"
    for obj in donors + [transfer_source]:
        bpy.data.objects.remove(obj, do_unlink=True)
    # Fill any isolated vertices that could not be mapped to the donor surface.
    fallback = 0
    for vertex in mesh.data.vertices:
        if sum(group.weight for group in vertex.groups) > 0.001:
            continue
        fallback += 1
        candidates = sorted((min((vertex.co - bone.head_local).length, (vertex.co - bone.tail_local).length), bone.name)
                            for bone in target.data.bones if bone.use_deform)
        group = mesh.vertex_groups.get(candidates[0][1]) or mesh.vertex_groups.new(name=candidates[0][1])
        group.add([vertex.index], 1., "REPLACE")
    target.data.pose_position = "POSE"
    scene = bpy.context.scene
    clip_names = ["Idle", "Rifle idle (low ready)", "Rifle walk (aiming)", "Rifle fire (single)", "Rifle reload"]
    target.animation_data_create()
    for name in clip_names:
        source_action = next(action for key, action in actions.items() if key == name or key.endswith(name))
        source.animation_data.action = source_action
        result = bpy.data.actions.new("Tactical / " + name)
        target.animation_data.action = result
        start, end = source_action.frame_range
        frames = list(range(math.ceil(start), math.floor(end) + 1))
        if not frames or frames[-1] < end:
            frames.append(end)
        for frame in frames:
            scene.frame_set(int(frame), subframe=frame % 1)
            for bone in target.pose.bones:
                bone.rotation_mode = "QUATERNION"
                source_pose = source.pose.bones[bone.name]
                desired = source_pose.matrix.to_quaternion()
                base = bone.bone.matrix_local if bone.parent is None else bone.parent.matrix @ bone.parent.bone.matrix_local.inverted() @ bone.bone.matrix_local
                bone.rotation_quaternion = base.to_quaternion().inverted() @ desired
                bone.location = Vector((0, 0, 0))
                if bone.parent is None:
                    delta = source_pose.matrix.translation - original_rest[bone.name].translation
                    bone.location = bone.bone.matrix_local.to_quaternion().inverted() @ delta
                    bone.keyframe_insert(data_path="location", frame=frame)
                bone.keyframe_insert(data_path="rotation_quaternion", frame=frame)
                bpy.context.view_layer.update()
        track = target.animation_data.nla_tracks.new()
        track.name = name
        track.strips.new(name, int(result.frame_range[0]), result)
    target.animation_data.action = None
    bpy.data.objects.remove(source, do_unlink=True)
    # Keep exactly the target motions, rather than exporting unrelated orphan actions.
    export(output / "TacticalSoldier.glb")
    calibrate_socket(output / "TacticalSoldier.glb")
    provenance(output, archive, "ab88f581b1ba46f2a0bd33de06040533",
               "Original full-detail mesh and PBR textures; normalized to 1.82 m and +Z forward; fitted skeleton, barycentric skin-weight transfer and rifle motions adapted from the existing sandbox Soldier. No decimation.")
    (output / "rigging-report.json").write_text(json.dumps(dict(vertices=len(mesh.data.vertices),
        bones=len(target.data.bones), fallback_weight_vertices=fallback, motions=clip_names,
        motion_source="../Soldier/Soldier-optimized.glb", motion_license="../Soldier/LICENSE.txt",
        limitation="Transferred skin weights and adapted poses require visual review, particularly hands and equipment."), indent=2) + "\n", encoding="utf-8")


def main():
    arguments = sys.argv[sys.argv.index("--") + 1:]
    downloads, project = [Path(arg).resolve() for arg in arguments[:2]]
    with tempfile.TemporaryDirectory(prefix="tdark-sketchfab-") as scratch:
        if "--soldier-only" not in arguments:
            weapon(downloads, project, Path(scratch))
        if "--weapon-only" not in arguments:
            soldier(downloads, project, Path(scratch))


if __name__ == "__main__":
    main()
