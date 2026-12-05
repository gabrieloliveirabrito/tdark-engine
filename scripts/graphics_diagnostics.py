"""Run reproducible GPU probes using temporary settings and the existing executable."""
import argparse
import json
from pathlib import Path
import subprocess
import time


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--project", type=Path, default=Path("examples/tdark-sandbox"))
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--backend", choices=["vulkan", "dx12"], default="vulkan")
    parser.add_argument("--reconstruction", choices=["Off", "Dlss", "Fsr"], default="Off")
    parser.add_argument("--fg", choices=["Off", "Dlss", "Fsr"], default="Off")
    parser.add_argument("--rt", choices=["Off", "Realtime", "Reference"], default="Off")
    parser.add_argument("--seconds", type=int, default=300)
    parser.add_argument("--game", action="store_true")
    parser.add_argument("--scene", type=Path)
    parser.add_argument("--hide-model", action="append", default=[])
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[1]
    project = args.project.resolve()
    output = args.output.resolve()
    output.mkdir(parents=True, exist_ok=True)
    manifest = json.loads((project / "project.json").read_text(encoding="utf-8"))
    saved = project / ".tdark/settings.json"
    original = saved.read_bytes() if saved.exists() else None
    settings = json.loads(original) if original else manifest["initial_settings"]
    settings["graphics"].update(
        backend="DirectX12" if args.backend == "dx12" else "Vulkan",
        reconstruction=args.reconstruction,
        frame_generation=args.fg,
        ray_tracing=args.rt,
    )
    settings_path = output / "settings.json"
    settings_path.write_text(json.dumps(settings, indent=2), encoding="utf-8")
    report = output / "render-report.json"
    command = [str(root / "target/debug/tdark-editor.exe"), "--project", str(project),
               "--backend", args.backend, "--diagnostic-settings", str(settings_path),
               "--render-report", str(report), "--frame-probe-seconds", str(args.seconds)]
    scene_path = args.scene or project / manifest["entry_scene"]
    scene = json.loads(scene_path.read_text(encoding="utf-8"))
    for entity in scene["entities"]:
        model = entity.get("gltf_asset", "").casefold()
        if any(part.casefold() in model for part in args.hide_model):
            entity["enabled"] = False
    snapshot = output / "scene.json"
    snapshot.write_text(json.dumps(scene, indent=2), encoding="utf-8")
    command += ["--scene", str(snapshot)]
    if args.game:
        command += ["--game-preview", "--game-module", str(
            project / "target/debug" / (manifest["game_crate"].replace("-", "_") + ".dll"))]
    (output / "invocation.json").write_text(json.dumps(command, indent=2), encoding="utf-8")
    with (output / "runtime.log").open("w", encoding="utf-8") as log:
        child = subprocess.Popen(command, cwd=root, stdout=log, stderr=log,
                                 creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
        started = time.monotonic()
        with (output / "timeline.jsonl").open("w", encoding="utf-8") as timeline:
            while child.poll() is None:
                try:
                    sample = json.loads(report.read_text(encoding="utf-8"))
                    timeline.write(json.dumps({"observed_seconds": time.monotonic() - started,
                                               **sample}) + "\n")
                    timeline.flush()
                except (OSError, ValueError):
                    pass
                time.sleep(1)
    unchanged = (saved.read_bytes() if saved.exists() else None) == original
    result = {"exit_code": child.returncode, "saved_settings_unchanged": unchanged}
    (output / "result.json").write_text(json.dumps(result, indent=2), encoding="utf-8")
    print(json.dumps(result))
    if child.returncode or not unchanged:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
