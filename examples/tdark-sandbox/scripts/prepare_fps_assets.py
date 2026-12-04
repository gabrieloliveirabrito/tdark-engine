"""Download original CC0 Poly Haven glTF assets with 2K PBR textures."""
from concurrent.futures import ThreadPoolExecutor
from hashlib import md5, sha256
import json
from pathlib import Path
from urllib.request import Request, urlopen

ROOT = Path(__file__).resolve().parents[1]


def download(url):
    request = Request(url, headers={"User-Agent": "TDark-local-asset-import/0.1"})
    with urlopen(request, timeout=90) as response:
        return response.read()


def prepare(asset):
    destination = ROOT / "Assets/polyhaven" / asset
    destination.mkdir(parents=True, exist_ok=True)
    manifest_path = destination / "provenance.json"
    if manifest_path.exists():
        manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
        entries = manifest["downloads"]
    else:
        metadata = json.loads(download("https://api.polyhaven.com/files/" + asset))
        model = metadata["gltf"]["2k"]["gltf"]
        entries = {asset + "_2k.gltf": {k: v for k, v in model.items() if k != "include"}, **model["include"]}

    def save(item):
        name, entry = item
        path = destination / name
        if not path.resolve().is_relative_to(destination.resolve()):
            raise ValueError("Asset path outside destination")
        data = path.read_bytes() if path.exists() else download(entry["url"])
        if entry.get("md5") and md5(data).hexdigest() != entry["md5"]:
            raise ValueError("Upstream checksum mismatch: " + name)
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
        return name, {"bytes": len(data), "sha256": sha256(data).hexdigest()}

    with ThreadPoolExecutor(max_workers=3) as workers:
        files = dict(workers.map(save, sorted(entries.items())))
    manifest = {
        "source": "https://polyhaven.com/a/" + asset,
        "license": "CC0-1.0",
        "license_url": "https://polyhaven.com/license",
        "resolution": "2k",
        "modifications": "None. Original geometry and PBR maps preserved.",
        "downloads": entries,
        "files": files,
    }
    manifest_path.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    license_file = ROOT / "Assets/flight-helmet/LICENSE-CC0.txt"
    (destination / "LICENSE-CC0.txt").write_bytes(license_file.read_bytes())
    print(json.dumps({"asset": asset, "files": len(files), "bytes": sum(f["bytes"] for f in files.values())}))


if __name__ == "__main__":
    for asset in ["bolt_action_rifle_7_62", "ammo_box"]:
        prepare(asset)
