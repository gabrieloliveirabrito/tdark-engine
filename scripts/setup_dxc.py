"""Install the pinned Microsoft DXC runtime beside a Windows engine executable."""
import argparse
import hashlib
import io
from pathlib import Path
import urllib.request
import zipfile

RELEASE = "v1.10.2611"
ARCHIVE = "dxc_2026_11_26.zip"
SHA256 = "c3a3a2ae487b80907671eb2b141749a875fe316f50de228d1bf20eb96374f113"
URL = f"https://github.com/microsoft/DirectXShaderCompiler/releases/download/{RELEASE}/{ARCHIVE}"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--destination", type=Path, default=Path("target/debug"))
    args = parser.parse_args()
    cache = Path("target/graphics-tools/dxc") / ARCHIVE
    if not cache.is_file():
        cache.parent.mkdir(parents=True, exist_ok=True)
        with urllib.request.urlopen(URL, timeout=60) as response:
            payload = response.read()
        if hashlib.sha256(payload).hexdigest() != SHA256:
            raise SystemExit("DXC archive hash mismatch")
        cache.write_bytes(payload)
    payload = cache.read_bytes()
    if hashlib.sha256(payload).hexdigest() != SHA256:
        raise SystemExit("Cached DXC archive hash mismatch")
    args.destination.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(io.BytesIO(payload)) as archive:
        for name in ["dxcompiler.dll", "dxil.dll"]:
            args.destination.joinpath(name).write_bytes(archive.read(f"bin/x64/{name}"))
        notices = args.destination / "dxc-licenses"
        notices.mkdir(exist_ok=True)
        for entry in archive.namelist():
            if Path(entry).name.lower().startswith("license") and not entry.endswith("/"):
                notices.joinpath(Path(entry).name).write_bytes(archive.read(entry))
    print(f"DXC {RELEASE} installed in {args.destination.resolve()} (SHA256 verified)")


if __name__ == "__main__":
    main()
