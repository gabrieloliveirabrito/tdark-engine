"""Cache the pinned official DXC compiler used by the experimental Vulkan renderer."""
import hashlib
import json
from pathlib import Path
import sys
import urllib.request
import zipfile

VERSION = "v1.10.2611"
URL = f"https://github.com/microsoft/DirectXShaderCompiler/releases/download/{VERSION}/dxc_2026_11_26.zip"
SHA256 = "c3a3a2ae487b80907671eb2b141749a875fe316f50de228d1bf20eb96374f113"


def main():
    if sys.platform != "win32":
        raise SystemExit("Instale o DXC oficial para seu SO e defina DXC_PATH para o executável com SPIR-V.")
    root = Path(__file__).resolve().parents[1]
    cache = root / "target/native-tools/dxc" / VERSION
    compiler = cache / "bin/x64/dxc.exe"
    if compiler.is_file() and (cache / "manifest.json").is_file():
        print(compiler)
        return
    cache.mkdir(parents=True, exist_ok=True)
    archive = cache / "dxc.zip"
    if not archive.exists():
        print(f"Downloading official DXC {VERSION} (32 MB)", flush=True)
        with urllib.request.urlopen(URL, timeout=60) as response, archive.open("xb") as output:
            while block := response.read(1024 * 1024):
                output.write(block)
    if hashlib.sha256(archive.read_bytes()).hexdigest() != SHA256:
        raise SystemExit("SHA-256 do DXC não corresponde ao release oficial; cache preservado para inspeção.")
    with zipfile.ZipFile(archive) as package:
        for entry in package.infolist():
            name = entry.filename.replace("\\", "/")
            if not name.startswith("bin/x64/") and not Path(name).name.startswith("LICENSE"):
                continue
            destination = (cache / name).resolve()
            if not destination.is_relative_to(cache.resolve()):
                raise SystemExit("Caminho inválido no pacote DXC")
            if entry.is_dir():
                continue
            destination.parent.mkdir(parents=True, exist_ok=True)
            destination.write_bytes(package.read(entry))
    if not compiler.is_file():
        raise SystemExit("O pacote não contém bin/x64/dxc.exe")
    (cache / "manifest.json").write_text(json.dumps({"version": VERSION, "sha256": SHA256, "source": URL}), encoding="utf-8")
    print(compiler)


if __name__ == "__main__":
    main()
