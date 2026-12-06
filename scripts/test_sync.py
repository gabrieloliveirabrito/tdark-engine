"""Exercise the actual synchronizer against an isolated copy of the rule set."""
from pathlib import Path
import importlib.util
import tempfile
import shutil
import unittest
import subprocess
import sys

spec = importlib.util.spec_from_file_location("sync", Path(__file__).with_name("sync_instructions.py"))
sync = importlib.util.module_from_spec(spec)
spec.loader.exec_module(sync)


def copy_rule_set(root):
    shutil.copytree(sync.ROOT / ".cursor", root / ".cursor")
    for name in sync.RULES + [".gitignore"]:
        shutil.copy2(sync.ROOT / name, root / name)


class SyncTests(unittest.TestCase):
    def test_concurrent_processes_keep_one_revision(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            copy_rule_set(root)
            path = root / "CLAUDE.md"
            path.write_text(sync.body(path) + "\nRegra concorrente.\n", encoding="utf-8")
            code = "import importlib.util,sys,pathlib; spec=importlib.util.spec_from_file_location('sync',sys.argv[1]); module=importlib.util.module_from_spec(spec); spec.loader.exec_module(module); module.ROOT=pathlib.Path(sys.argv[2]); module.sync(); module.sync(check=True)"
            processes = [subprocess.Popen([sys.executable, "-c", code, str(Path(sync.__file__)), str(root)]) for _ in range(4)]
            for process in processes:
                self.assertEqual(process.wait(timeout=15), 0)
            self.assertEqual(len({sync.body(root / f) for f in sync.RULES}), 1)
            self.assertIn("Regra concorrente", sync.body(root / "AGENTS.md"))

    def test_empty_save_does_not_erase_other_rules(self):
        original = sync.ROOT
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            copy_rule_set(root)
            previous = (root / "AGENTS.md").read_bytes()
            (root / "CLAUDE.md").write_text("", encoding="utf-8")
            sync.ROOT = root
            try:
                with self.assertRaises(ValueError):
                    sync.sync()
                self.assertEqual((root / "AGENTS.md").read_bytes(), previous)
            finally:
                sync.ROOT = original

    def test_bidirectional_rules_ignore_extras_and_conflicts(self):
        original = sync.ROOT
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            copy_rule_set(root)
            sync.ROOT = root
            try:
                sync.sync(check=True)
                for source in sync.RULES:
                    (root / source).write_text(sync.body(root / source) + "\nNova regra.\n", encoding="utf-8")
                    sync.sync()
                    self.assertEqual(len({sync.body(root / f) for f in sync.RULES}), 1)
                old = (root / "AGENTS.md").read_text(encoding="utf-8")
                (root / ".gitignore").write_text((root / ".gitignore").read_text(encoding="utf-8") + "cache2/\n", encoding="utf-8")
                sync.sync()
                self.assertNotEqual(old, (root / "AGENTS.md").read_text(encoding="utf-8"))
                (root / ".cursor/rules/extra.mdc").write_text("Regra adicional", encoding="utf-8")
                sync.sync()
                sync.sync(check=True)
                self.assertIn("Regra adicional", (root / "AGENTS.md").read_text(encoding="utf-8"))
                self.assertIn("Regra adicional", (root / "CLAUDE.md").read_text(encoding="utf-8"))
                (root / "AGENTS.md").write_text("Corpo A", encoding="utf-8")
                (root / "CLAUDE.md").write_text("Corpo B", encoding="utf-8")
                with self.assertRaises(ValueError):
                    sync.sync()
                sync.sync(source="AGENTS.md")
                sync.sync(check=True)
            finally:
                sync.ROOT = original

    def test_rule_line_endings_keep_revision_but_content_changes_do_not(self):
        original = sync.ROOT
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            copy_rule_set(root)
            for suffix in (".md", ".mdc"):
                (root / ".cursor/rules" / ("line-endings" + suffix)).write_bytes(b"Regra adicional.\n")
            sync.ROOT = root
            try:
                sync.sync()
                manifest = (root / ".cursor/sync-state.json").read_bytes()
                for path in (root / ".cursor/rules").iterdir():
                    if path.suffix in {".md", ".mdc"}:
                        text = path.read_text(encoding="utf-8")
                        path.write_bytes(text.replace("\n", "\r\n").encode("utf-8"))
                self.assertEqual(sync.sync(check=True), [])
                self.assertEqual(sync.sync(), [])
                self.assertEqual((root / ".cursor/sync-state.json").read_bytes(), manifest)
                for path in (root / ".cursor/rules").iterdir():
                    if path.suffix in {".md", ".mdc"}:
                        path.write_bytes(path.read_bytes().replace(b"\r\n", b"\n"))
                self.assertEqual(sync.sync(check=True), [])
                (root / ".cursor/rules/line-endings.mdc").write_bytes(b"Regra alterada.\n")
                with self.assertRaisesRegex(ValueError, "Sincroniza"):
                    sync.sync(check=True)
            finally:
                sync.ROOT = original

    def test_binary_extras_keep_original_bytes(self):
        original = sync.ROOT
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            copy_rule_set(root)
            path = root / ".cursor/extra.bin"
            path.write_bytes(b"\x00\xff\r\n")
            sync.ROOT = root
            try:
                sync.sync()
                sync.sync(check=True)
                path.write_bytes(b"\x00\xff\n")
                with self.assertRaisesRegex(ValueError, "Sincroniza"):
                    sync.sync(check=True)
            finally:
                sync.ROOT = original


if __name__ == "__main__":
    unittest.main()
