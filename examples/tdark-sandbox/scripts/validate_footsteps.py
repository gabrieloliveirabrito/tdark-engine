"""Validate real child-process audio events and decode the selected demo WAVs."""
from pathlib import Path
import argparse
import collections
import hashlib
import json
import math
import os
import subprocess
import tempfile
import time
import wave

ROOT = Path(__file__).resolve().parents[1]


def atomic_json(path, value):
    temporary = path.with_suffix(".tmp")
    temporary.write_text(json.dumps(value), encoding="utf-8")
    for attempt in range(20):
        try:
            os.replace(temporary, path)
            return
        except PermissionError:
            if attempt == 19:
                raise
            time.sleep(0.005)


def validate(runtime, scene_path, report_path):
    scene = json.loads(scene_path.read_text(encoding="utf-8"))
    player_id = next(e["id"] for e in scene["entities"] if e["name"] == "Living")
    player = next(e for e in scene["entities"] if e["id"] == player_id)
    target_ticks = max(160, math.ceil(12 / player["living"]["speed"] * 60))
    frame = dict(direction=[1, 0, 0], jump=False, interact=False, paused=False,
                 stop=False, sequence=1, acknowledged_footstep=0)
    events = {}
    with tempfile.TemporaryDirectory(prefix="tdark-audio-") as temporary:
        session = Path(temporary).resolve()
        assert session.is_relative_to(Path(tempfile.gettempdir()).resolve())
        atomic_json(session / "initial.json", scene)
        atomic_json(session / "input.json", frame)
        process = subprocess.Popen([str(runtime), "--headless-session", str(session)],
                                   creationflags=subprocess.CREATE_NO_WINDOW if os.name == "nt" else 0)
        try:
            deadline = time.monotonic() + max(12, target_ticks / 60 + 8)
            snapshot = None
            while time.monotonic() < deadline:
                if process.poll() is not None:
                    raise RuntimeError(f"Runtime exited early: {process.returncode}")
                try:
                    snapshot = json.loads((session / "snapshot.json").read_text(encoding="utf-8"))
                except (OSError, ValueError):
                    snapshot = None
                if snapshot:
                    for event in snapshot["footstep_events"]:
                        events.setdefault(event["sequence"], event)
                        frame["acknowledged_footstep"] = max(frame["acknowledged_footstep"], event["sequence"])
                    if snapshot["metrics"]["tick"] >= target_ticks:
                        break
                frame["sequence"] += 1
                atomic_json(session / "input.json", frame)
                time.sleep(0.01)
            else:
                raise TimeoutError(f"Runtime did not reach {target_ticks} ticks")
            frame.update(stop=True, sequence=frame["sequence"] + 1)
            atomic_json(session / "input.json", frame)
            process.wait(timeout=3)
            assert process.returncode == 0
        finally:
            if process.poll() is None:
                process.kill()
                process.wait(timeout=3)
    player_events = [e for e in events.values() if e["entity"] == player_id]
    counts = collections.Counter(e["surface"] for e in player_events)
    assert all(counts[s] > 0 for s in ("stone", "wood", "metal")), counts
    source = player["footsteps"].get("animation_source")
    animator = next(e["animator"] for e in scene["entities"] if e["id"] == source["id"]) if source else player.get("animator")
    if animator and player["footsteps"].get("mode", "Auto") != "Distance":
        duration = animator["duration_seconds"]
        for event in player_events:
            phase = event["tick"] / 60 * animator["speed"] % duration
            error = min(min(abs(phase - marker), duration - abs(phase - marker)) for marker in animator["foot_markers"])
            assert error < 1 / 60 + 0.002, (event, phase, error)
    samples = {}
    for event in player_events:
        path = (ROOT / "Assets" / event["sample"]).resolve()
        assert path.is_relative_to((ROOT / "Assets").resolve())
        assert event["sample"].startswith(f"step-{event['surface']}-")
        with wave.open(str(path)) as audio:
            assert audio.getnchannels() == 1 and audio.getsampwidth() == 2
            frames = audio.readframes(audio.getnframes())
            assert any(frames)
            samples[event["sample"]] = dict(sample_rate=audio.getframerate(), frames=audio.getnframes(),
                                           sha256=hashlib.sha256(path.read_bytes()).hexdigest())
    report = dict(runtime=str(runtime.relative_to(ROOT)), scene=str(scene_path.relative_to(ROOT)),
                  animator=animator, runtime_sha256=hashlib.sha256(runtime.read_bytes()).hexdigest(),
                  transport="real child process / atomic JSON / acknowledgements", tick=snapshot["metrics"]["tick"],
                  surfaces=dict(counts), events=player_events, decoded_samples=samples,
                  human_auditory_review=False, note="Contact selection and WAV decoding; no perceptual audio claim")
    atomic_json(report_path, report)
    print(json.dumps(dict(report=str(report_path), surfaces=dict(counts), decoded_samples=len(samples))))


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--runtime", type=Path, default=ROOT / "target/release" / ("tdark-sandbox.exe" if os.name == "nt" else "tdark-sandbox"))
    parser.add_argument("--scene", type=Path, default=ROOT / "Assets/Scenes/sandbox.json")
    parser.add_argument("--report", type=Path, default=ROOT / "docs/captures/audio-events.json")
    args = parser.parse_args()
    validate(args.runtime.resolve(), args.scene.resolve(), args.report.resolve())
