"""Prepare optional DLSS Ray Reconstruction build inputs under ignored target/."""
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys
import urllib.request
import zipfile

ROOT = Path(__file__).resolve().parents[1]
TOOLS = ROOT / "target" / "graphics-tools"
SDK = TOOLS / "dlss-v310.9.1"
VULKAN = TOOLS / "vulkan-headers"
PYTHON = TOOLS / "python"
HEADERS_REVISION = "v1.4.321"


def fetch(url, destination):
    if destination.exists():
        return
    destination.parent.mkdir(parents=True, exist_ok=True)
    request = urllib.request.Request(url, headers={"User-Agent": "TDark-build-setup/1.0"})
    with urllib.request.urlopen(request, timeout=120) as response:
        data = response.read()
    temporary = destination.with_suffix(destination.suffix + ".tmp")
    temporary.write_bytes(data)
    temporary.replace(destination)
    print(f"Downloaded {destination.name}: {len(data):,} bytes", flush=True)


def main():
    TOOLS.mkdir(parents=True, exist_ok=True)
    tree_file = TOOLS / "dlss-v310.9.1-tree.json"
    fetch("https://api.github.com/repos/NVIDIA/DLSS/git/trees/v310.9.1?recursive=1", tree_file)
    tree = json.loads(tree_file.read_text(encoding="utf-8"))
    required = {
        "lib/Windows_x86_64/x64/nvsdk_ngx_d.lib",
        "lib/Windows_x86_64/rel/nvngx_dlss.dll",
        "lib/Windows_x86_64/rel/nvngx_dlssd.dll",
        "LICENSE.txt",
    }
    manifest = []
    for item in tree["tree"]:
        path = item["path"]
        if item["type"] != "blob" or not (path.startswith("include/") or path in required):
            continue
        destination = SDK / path
        fetch(f"https://raw.githubusercontent.com/NVIDIA/DLSS/v310.9.1/{path}", destination)
        data = destination.read_bytes()
        digest = hashlib.sha1(f"blob {len(data)}\0".encode() + data).hexdigest()
        if digest != item["sha"]:
            raise RuntimeError(f"Git blob hash mismatch: {path}")
        manifest.append({"path": path, "sha256": hashlib.sha256(data).hexdigest()})
    if not (SDK / "lib/Windows_x86_64/x64/nvsdk_ngx_d.lib").exists():
        raise RuntimeError("Expected NGX import library was not found in this SDK")
    archive = TOOLS / f"vulkan-headers-{HEADERS_REVISION}.zip"
    fetch(f"https://codeload.github.com/KhronosGroup/Vulkan-Headers/zip/refs/tags/{HEADERS_REVISION}", archive)
    with zipfile.ZipFile(archive) as bundle:
        for item in bundle.infolist():
            parts = Path(item.filename).parts
            if len(parts) < 3 or parts[1] != "include" or item.is_dir():
                continue
            relative = Path(*parts[2:])
            if ".." in relative.parts or relative.is_absolute():
                raise RuntimeError("Unsafe archive path")
            destination = VULKAN / "Include" / relative
            destination.parent.mkdir(parents=True, exist_ok=True)
            destination.write_bytes(bundle.read(item))
    if not (PYTHON / "clang/native/libclang.dll").exists():
        subprocess.run([sys.executable, "-m", "pip", "install", "--target", str(PYTHON), "libclang==18.1.1", "--disable-pip-version-check"], check=True)
    SDK.joinpath("tdark-provenance.json").write_text(json.dumps({"tree": tree["sha"], "files": manifest}, indent=2) + "\n", encoding="utf-8")
    for library in (SDK / "lib/Windows_x86_64/rel").glob("*.dll"):
        destination = ROOT / "target/debug" / library.name
        destination.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(library, destination)
    print("Build environment (current PowerShell session):")
    print(f"$env:DLSS_SDK = '{SDK}'")
    print(f"$env:VULKAN_SDK = '{VULKAN}'")
    print(f"$env:LIBCLANG_PATH = '{PYTHON / 'clang/native'}'")
    print("cargo build -p tdark-desktop --bins --features dlss-rr")


if __name__ == "__main__":
    main()
