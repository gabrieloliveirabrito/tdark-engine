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
    parser.add_argument("--mcp", action="store_true")
    parser.add_argument("--scene", type=Path)
    parser.add_argument("--hide-model", action="append", default=[])
    parser.add_argument("--freeze-model", action="append", default=[])
    parser.add_argument("--disable-class", action="append", default=[])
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
    if args.mcp:
        command.append("--mcp")
    scene_path = args.scene or project / manifest["entry_scene"]
    scene = json.loads(scene_path.read_text(encoding="utf-8"))
    for entity in scene["entities"]:
        model = (entity.get("gltf_asset") or "").casefold()
        if any(part.casefold() in model for part in args.hide_model):
            entity["enabled"] = False
        if any(part.casefold() in model for part in args.freeze_model):
            entity.pop("animator", None)
        rust_type = (entity.get("class") or {}).get("rust_type", "")
        if any(part.casefold() in rust_type.casefold() for part in args.disable_class):
            entity.pop("class", None)
            entity.pop("navigation", None)
            entity.pop("living", None)
    snapshot = output / "scene.json"
    snapshot.write_text(json.dumps(scene, indent=2), encoding="utf-8")
    command += ["--scene", str(snapshot)]
    if args.game:
        command += ["--game-preview", "--game-module", str(
            project / "target/debug" / (manifest["game_crate"].replace("-", "_") + ".dll"))]
    (output / "invocation.json").write_text(json.dumps(command, indent=2), encoding="utf-8")
    child = None
    timed_out = False
    try:
        with (output / "runtime.log").open("w", encoding="utf-8") as log:
            child = subprocess.Popen(command, cwd=root, stdout=log, stderr=log,
                                     creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
            started = time.monotonic()
            with (output / "timeline.jsonl").open("w", encoding="utf-8") as timeline:
                while child.poll() is None:
                    if time.monotonic() - started > args.seconds + 60:
                        timed_out = True
                        break
                    try:
                        sample = json.loads(report.read_text(encoding="utf-8"))
                        timeline.write(json.dumps({"observed_seconds": time.monotonic() - started,
                                                   **sample}) + "\n")
                        timeline.flush()
                    except (OSError, ValueError):
                        pass
                    time.sleep(1)
    finally:
        if child is not None and child.poll() is None:
            child.terminate()
            try:
                child.wait(timeout=10)
            except subprocess.TimeoutExpired:
                child.kill()
                child.wait()
        unchanged = (saved.read_bytes() if saved.exists() else None) == original
        if not unchanged:
            if original is None:
                saved.unlink(missing_ok=True)
            else:
                saved.write_bytes(original)
    try:
        camera_active = json.loads(report.read_text(encoding="utf-8")).get("scene_camera_active")
    except (OSError, ValueError):
        camera_active = None
    result = {"exit_code": child.returncode, "timed_out": timed_out,
              "saved_settings_unchanged": unchanged, "scene_camera_active": camera_active}
    (output / "result.json").write_text(json.dumps(result, indent=2), encoding="utf-8")
    print(json.dumps(result))
    if child.returncode or timed_out or not unchanged or camera_active is not True:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
