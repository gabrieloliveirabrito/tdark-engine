"""Package host binaries, the source SDK, example project and licenses."""
from pathlib import Path
import argparse
import json
import platform
import shutil
import subprocess
import sys

root = Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser()
parser.add_argument("--profile", choices=["debug", "release"], default="release")
parser.add_argument("--target", help="Rust target triple used for the build")
args = parser.parse_args()
suffix = ".exe" if sys.platform == "win32" else ""
target_label = args.target or f"{platform.system().lower()}-{platform.machine().lower()}"
destination = root / "dist/packages" / f"tdark-0.1.0-{target_label}"
symbols_destination = destination.with_name(destination.name + "-symbols")
build_dir = root / "target" / args.profile if not args.target else root / "target" / args.target / args.profile
destination.mkdir(parents=True, exist_ok=True)
if sys.platform == "win32":
    for name in ["dxcompiler.dll", "dxil.dll"]:
        dependency = build_dir / name
        if not dependency.is_file():
            parser.exit(1, f"Prepare o compilador DX12: python scripts/setup_dxc.py --destination {build_dir}\n")
        shutil.copy2(dependency, destination / name)
    if (build_dir / "dxc-licenses").is_dir():
        shutil.copytree(build_dir / "dxc-licenses", destination / "dxc-licenses", dirs_exist_ok=True)
for name in ["tdark-editor", "tdark-runtime"]:
    source = build_dir / (name + suffix)
    if not source.exists():
        parser.exit(1, f"Compile primeiro: cargo build -p tdark-desktop --bins {'--release' if args.profile == 'release' else ''}\n")
    shutil.copy2(source, destination / source.name)
    pdb = source.with_suffix(".pdb")
    if not pdb.exists():
        pdb = source.with_name(source.stem.replace("-", "_") + ".pdb")
    if pdb.exists():
        symbols = symbols_destination
        symbols.mkdir(exist_ok=True)
        shutil.copy2(pdb, symbols / pdb.name)
    for debug_file in [source.with_suffix(".dwp"), source.with_name(source.stem.replace("-", "_") + ".dwp"), source.with_suffix(".dSYM"), source.with_name(source.name + ".dSYM")]:
        if debug_file.exists():
            symbols = symbols_destination
            symbols.mkdir(exist_ok=True)
            if debug_file.is_dir():
                shutil.copytree(debug_file, symbols / debug_file.name, dirs_exist_ok=True)
            else:
                shutil.copy2(debug_file, symbols / debug_file.name)
shutil.copytree(
    root / "examples/tdark-sandbox",
    destination / "examples/tdark-sandbox",
    dirs_exist_ok=True,
    ignore=shutil.ignore_patterns(".tdark", ".git", "target", "dist", "*.log"),
)
sdk = destination / "sdk/tdark-engine"
sdk.mkdir(parents=True, exist_ok=True)
example_manifest = destination / "examples/tdark-sandbox/Cargo.toml"
example_manifest.write_text(
    example_manifest.read_text(encoding="utf-8").replace(
        '../../crates/', '../../sdk/tdark-engine/crates/'
    ).replace('../../vendor/', '../../sdk/tdark-engine/vendor/'), encoding="utf-8",
)
for name in ["Cargo.toml", "Cargo.lock", "LICENSE-MIT", "LICENSE-APACHE"]:
    shutil.copy2(root / name, sdk / name)
shutil.copytree(
    root / "crates", sdk / "crates", dirs_exist_ok=True,
    ignore=shutil.ignore_patterns("target", ".tdark", "dist"),
)
shutil.copytree(root / "vendor", sdk / "vendor", dirs_exist_ok=True)
for name in ["LICENSE-MIT", "LICENSE-APACHE", "README.md"]:
    shutil.copy2(root / name, destination / name)
if (root / "THIRD-PARTY-NOTICES.txt").exists():
    shutil.copy2(root / "THIRD-PARTY-NOTICES.txt", destination / "THIRD-PARTY-NOTICES.txt")
for name in ["PLAN.md", "STATUS.md", "ARCHITECTURE.md", "ACCEPTANCE.md"]:
    (destination / "docs").mkdir(exist_ok=True)
    shutil.copy2(root / "docs" / name, destination / "docs" / name)
(destination / "START_HERE.txt").write_text("Windows: run-editor.cmd ou run-game.cmd\nLinux/macOS: ./run-editor.sh ou ./run-game.sh\nMantenha examples/ junto dos executaveis. As instrucoes cargo no README sao para compilar o repositorio fonte.\n", encoding="utf-8")
(destination / "run-editor.cmd").write_text('@cd /d "%~dp0"\n@tdark-editor.exe\n', encoding="utf-8")
(destination / "run-game.cmd").write_text('@cd /d "%~dp0"\n@tdark-runtime.exe %*\n', encoding="utf-8")
for name, binary in [("run-editor.sh", "tdark-editor"), ("run-game.sh", "tdark-runtime")]:
    script = destination / name
    script.write_text(f'#!/bin/sh\ncd "$(dirname "$0")"\nexec ./{binary} "$@"\n', encoding="utf-8", newline="\n")
    script.chmod(0o755)
files = {p.relative_to(destination).as_posix(): p.stat().st_size for p in destination.rglob("*") if p.is_file() and p != destination / "package.json"}
(destination / "package.json").write_text(json.dumps({"profile": args.profile, "os": platform.system(), "arch": args.target.split("-")[0] if args.target else platform.machine(), "target": args.target, "files": files}, indent=2), encoding="utf-8")
archive = shutil.make_archive(str(destination), "zip", destination)
print(archive)
if symbols_destination.exists():
    print(shutil.make_archive(str(symbols_destination), "zip", symbols_destination))
