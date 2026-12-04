"""Collect package metadata and bundled license texts from the locked Cargo graph."""
from pathlib import Path
import json
import subprocess

root = Path(__file__).resolve().parents[1]
data = json.loads(subprocess.check_output(["cargo", "metadata", "--locked", "--format-version", "1"], cwd=root))
parts = ["TDark Engine — third-party package notices\nGenerated from Cargo.lock; package names, versions and upstream license texts.\n"]
inventory = []
for package in sorted(data["packages"], key=lambda p: (p["name"], p["version"])):
    if package["source"] is None:
        continue
    directory = Path(package["manifest_path"]).parent
    candidates = set(directory.glob("LICENSE*")) | set(directory.glob("COPYING*")) | set(directory.glob("OFL*"))
    if package.get("license_file"):
        candidates.add(directory / package["license_file"])
    for fonts in [directory / "fonts", directory / "assets"]:
        if fonts.exists():
            candidates.update(fonts.rglob("*LICENSE*"))
            candidates.update(fonts.rglob("OFL*"))
    entry = {key: package.get(key) for key in ["name", "version", "license", "repository"]}
    entry["license_files"] = []
    parts.append(f"\n{'=' * 72}\n{package['name']} {package['version']}\nLicense: {package.get('license')}\nUpstream: {package.get('repository')}\n")
    for path in sorted(candidates):
        if path.is_file() and path.stat().st_size < 1_000_000:
            text = path.read_text(encoding="utf-8", errors="replace")
            parts.append(f"\n--- {path.relative_to(directory).as_posix()} ---\n{text}\n")
            entry["license_files"].append(path.relative_to(directory).as_posix())
    inventory.append(entry)
(root / "THIRD-PARTY-NOTICES.txt").write_text("\n".join(parts), encoding="utf-8", newline="\n")
(root / "docs/dependencies.json").write_text(json.dumps(inventory, indent=2, ensure_ascii=False) + "\n", encoding="utf-8", newline="\n")
print(f"Collected {len(inventory)} locked third-party packages")
