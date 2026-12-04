"""Losslessly compact shared glTF vertex accessors per material primitive.

Run using Blender's Python (NumPy is bundled), with -- source.glb output.glb.
Geometry, skinning, animation, morph values and embedded images are preserved.
"""
import copy
import hashlib
import json
from pathlib import Path
import struct
import sys

import numpy as np

TYPES = {5120: "i1", 5121: "u1", 5122: "<i2", 5123: "<u2", 5125: "<u4", 5126: "<f4"}
WIDTHS = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}


def main():
    source, destination = (Path(value).resolve() for value in sys.argv[sys.argv.index("--") + 1:])
    data = source.read_bytes()
    json_size = struct.unpack_from("<I", data, 12)[0]
    document = json.loads(data[20:20 + json_size])
    binary = bytearray(data[28 + json_size:])
    if len(document["buffers"]) != 1 or document["buffers"][0].get("uri"):
        raise ValueError("Expected one embedded binary buffer")
    cache = {}
    zero_views = {}

    def view(index, offset, count, width, dtype):
        descriptor = document["bufferViews"][index]
        dtype = np.dtype(dtype)
        start = descriptor.get("byteOffset", 0) + offset
        stride = descriptor.get("byteStride", dtype.itemsize * width)
        return np.ndarray((count, width), dtype=dtype, buffer=binary,
                          offset=start, strides=(stride, dtype.itemsize)).copy()

    def read(index):
        if index in cache:
            return cache[index]
        accessor = document["accessors"][index]
        count, width = accessor["count"], WIDTHS[accessor["type"]]
        dtype = TYPES[accessor["componentType"]]
        values = view(accessor["bufferView"], accessor.get("byteOffset", 0), count, width, dtype) if "bufferView" in accessor else np.zeros((count, width), dtype=dtype)
        sparse = accessor.get("sparse")
        if sparse:
            indices = sparse["indices"]
            indices = view(indices["bufferView"], indices.get("byteOffset", 0), sparse["count"], 1, TYPES[indices["componentType"]]).ravel()
            replacement = sparse["values"]
            values[indices] = view(replacement["bufferView"], replacement.get("byteOffset", 0), sparse["count"], width, dtype)
        cache[index] = values
        return values

    def append_view(values):
        binary.extend(b"\0" * (-len(binary) % 4))
        offset = len(binary)
        encoded = values.tobytes(order="C")
        binary.extend(encoded)
        index = len(document["bufferViews"])
        document["bufferViews"].append(dict(buffer=0, byteOffset=offset, byteLength=len(encoded)))
        return index

    def write(original, values, sparse=False):
        descriptor = copy.deepcopy(original)
        for key in ["bufferView", "byteOffset", "sparse"]:
            descriptor.pop(key, None)
        descriptor["count"] = len(values)
        if "min" in descriptor:
            descriptor["min"] = values.min(axis=0).tolist()
        if "max" in descriptor:
            descriptor["max"] = values.max(axis=0).tolist()
        if sparse:
            indices = np.flatnonzero(np.any(values != 0, axis=1)).astype("<u4")
            if len(indices):
                descriptor["sparse"] = dict(count=len(indices),
                    indices=dict(bufferView=append_view(indices), componentType=5125),
                    values=dict(bufferView=append_view(values[indices])))
            else:
                # Some glTF validators reject an implicit all-zero accessor.
                # Share one explicit zero view for equal-sized morph arrays.
                key = (values.shape, values.dtype.str)
                if key not in zero_views:
                    zero_views[key] = append_view(values)
                descriptor["bufferView"] = zero_views[key]
        else:
            descriptor["bufferView"] = append_view(values)
        index = len(document["accessors"])
        document["accessors"].append(descriptor)
        return index

    before, after, triangles = 0, 0, 0
    for mesh in document["meshes"]:
        for primitive in mesh["primitives"]:
            if primitive.get("mode", 4) != 4:
                raise ValueError("Only indexed triangles are supported")
            indices = read(primitive["indices"]).ravel()
            used, remapped = np.unique(indices, return_inverse=True)
            before += len(read(primitive["attributes"]["POSITION"]))
            after += len(used)
            triangles += len(indices) // 3
            primitive["indices"] = write(dict(componentType=5125, type="SCALAR"), remapped.astype("<u4").reshape(-1, 1))
            for semantic, index in list(primitive["attributes"].items()):
                primitive["attributes"][semantic] = write(document["accessors"][index], read(index)[used])
            for target in primitive.get("targets", []):
                for semantic, index in list(target.items()):
                    target[semantic] = write(document["accessors"][index], read(index)[used], sparse=True)
            if not np.array_equal(used[remapped], indices):
                raise RuntimeError("Triangle index mapping changed")
    document["buffers"][0]["byteLength"] = len(binary)
    encoded = json.dumps(document, separators=(",", ":"), ensure_ascii=False).encode()
    encoded += b" " * (-len(encoded) % 4)
    binary.extend(b"\0" * (-len(binary) % 4))
    output = struct.pack("<4sII", b"glTF", 2, 28 + len(encoded) + len(binary))
    output += struct.pack("<I4s", len(encoded), b"JSON") + encoded
    output += struct.pack("<I4s", len(binary), b"BIN\0") + binary
    destination.write_bytes(output)
    report = dict(source=source.name, source_sha256=hashlib.sha256(data).hexdigest(),
                  output=destination.name, output_sha256=hashlib.sha256(output).hexdigest(),
                  primitive_vertices_before=before, primitive_vertices_after=after,
                  triangles_preserved=triangles, animations_preserved=len(document.get("animations", [])),
                  modification="Unused vertex rows removed per primitive; no triangle decimation, image changes, bone changes or morph loss.")
    destination.with_suffix(".compaction.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(report))


if __name__ == "__main__":
    main()
