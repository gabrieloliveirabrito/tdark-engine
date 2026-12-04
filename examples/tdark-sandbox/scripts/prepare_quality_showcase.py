"""Download the CC0 Flight Helmet from Khronos and record pinned provenance.

Only model data is downloaded; upstream code is never executed. Original meshes
and PNG textures are preserved without simplification or recompression.
"""

from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
from pathlib import Path
from urllib.parse import quote, unquote
from urllib.request import Request, urlopen


ROOT = Path(__file__).resolve().parents[1]
REPOSITORY = "KhronosGroup/glTF-Sample-Assets"
MODEL = "Models/FlightHelmet"
DESTINATION = ROOT / "Assets/flight-helmet"


def download(url):
    request = Request(url, headers={"User-Agent": "TDark-asset-import/0.1"})
    with urlopen(request, timeout=90) as response:
        return response.read()


def main():
    DESTINATION.mkdir(parents=True, exist_ok=True)
    provenance_file = DESTINATION / "provenance.json"
    if provenance_file.exists():
        commit = json.loads(provenance_file.read_text(encoding="utf-8"))["commit"]
    else:
        commit = json.loads(download(
            f"https://api.github.com/repos/{REPOSITORY}/commits/main"
        ))["sha"]
    base = f"https://raw.githubusercontent.com/{REPOSITORY}/{commit}/{MODEL}"
    document_data = download(f"{base}/glTF/FlightHelmet.gltf")
    document = json.loads(document_data)
    names = {"FlightHelmet.gltf"}
    for collection in ["buffers", "images"]:
        for item in document.get(collection, []):
            uri = item.get("uri", "")
            if uri and not uri.startswith("data:"):
                name = unquote(uri)
                if ":" in name or not (DESTINATION / name).resolve().is_relative_to(DESTINATION.resolve()):
                    raise ValueError(f"Unsafe asset URI: {uri}")
                names.add(name)

    def save(name):
        path = DESTINATION / name
        if name == "FlightHelmet.gltf":
            data = document_data
        elif path.exists():
            data = path.read_bytes()
        else:
            data = download(f"{base}/glTF/{quote(name, safe='/')}")
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
        return name, {"bytes": len(data), "sha256": sha256(data).hexdigest()}

    with ThreadPoolExecutor(max_workers=4) as workers:
        files = dict(workers.map(save, sorted(names)))
    (DESTINATION / "UPSTREAM-README.md").write_bytes(download(f"{base}/README.md"))
    (DESTINATION / "LICENSE-CC0.txt").write_bytes(download(
        "https://creativecommons.org/publicdomain/zero/1.0/legalcode.txt"
    ))
    provenance = {
        "source": f"https://github.com/{REPOSITORY}/tree/{commit}/{MODEL}",
        "commit": commit,
        "license": "CC0-1.0",
        "credit": "2018 Public; Gary Hsu, conversion from Maya",
        "modifications": "None. Original geometry and PNG textures preserved.",
        "files": files,
    }
    provenance_file.write_text(json.dumps(provenance, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({"files": len(files), "bytes": sum(f["bytes"] for f in files.values()), "commit": commit}))


if __name__ == "__main__":
    main()
