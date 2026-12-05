"""Run editor with instruction synchronization alive for the whole session."""
from pathlib import Path
import subprocess
import sys

root = Path(__file__).resolve().parents[1]
subprocess.run([sys.executable, "scripts/sync_instructions.py"], cwd=root, check=True)
subprocess.run(["git", "config", "core.hooksPath", ".githooks"], cwd=root, check=True)
watcher = subprocess.Popen([sys.executable, "scripts/sync_instructions.py", "--watch"], cwd=root)
try:
    subprocess.run(["cargo", "build", "-p", "tdark-desktop", "--bins"], cwd=root, check=True)
    subprocess.run([str(root / "target/debug/tdark-editor"), *sys.argv[1:]], cwd=root, check=True)
finally:
    watcher.terminate()
