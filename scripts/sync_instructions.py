"""Synchronize instruction bodies and revisions; no external dependencies."""
from pathlib import Path
import argparse
import hashlib
import json
import time
import os
from contextlib import contextmanager

ROOT = Path(__file__).resolve().parents[1]
RULES = ["AGENTS.md", "CLAUDE.md", ".cursor/rules/project.mdc"]
MARK = "<!-- instructions-revision: "
IGNORE_MARK = "# instructions-revision: "
FRONT = '---\ndescription: Regras compartilhadas do projeto TDark\nalwaysApply: true\n---\n\n'
EXTRA_START = "<!-- cursor-additional-rules:start -->"
EXTRA_END = "<!-- cursor-additional-rules:end -->"


def body(path):
    text = path.read_text(encoding="utf-8") if path.exists() else ""
    if text.startswith("---\n"):
        text = text.split("---\n", 2)[-1].lstrip("\n")
    text = text.split(EXTRA_START, 1)[0]
    return "\n".join(line for line in text.splitlines() if not line.startswith(MARK)).strip() + "\n"


def digest(text):
    return hashlib.sha256(text.encode()).hexdigest()


def extra_digest(path):
    if path.suffix in {".md", ".mdc"}:
        return digest(path.read_text(encoding="utf-8"))
    return hashlib.sha256(path.read_bytes()).hexdigest()


@contextmanager
def exclusive():
    directory = ROOT / ".tdark"
    directory.mkdir(exist_ok=True)
    with (directory / "instructions.lock").open("a+b") as handle:
        if handle.seek(0, 2) == 0:
            handle.write(b"0")
            handle.flush()
        handle.seek(0)
        if os.name == "nt":
            import msvcrt
            msvcrt.locking(handle.fileno(), msvcrt.LK_LOCK, 1)
        else:
            import fcntl
            fcntl.flock(handle.fileno(), fcntl.LOCK_EX)
        try:
            yield
        finally:
            handle.seek(0)
            if os.name == "nt":
                msvcrt.locking(handle.fileno(), msvcrt.LK_UNLCK, 1)
            else:
                fcntl.flock(handle.fileno(), fcntl.LOCK_UN)


def sync(check=False, source=None):
    with exclusive():
        return synchronize(check, source)


def synchronize(check=False, source=None):
    manifest_path = ROOT / ".cursor/sync-state.json"
    previous = json.loads(manifest_path.read_text()) if manifest_path.exists() else {}
    bodies = {name: body(ROOT / name) for name in RULES if (ROOT / name).exists()}
    changed = [name for name, value in bodies.items() if digest(value) != previous.get("body")]
    candidates = {bodies[name] for name in changed}
    if source:
        if source not in RULES:
            raise ValueError("--source must name a managed rule file")
        canonical = bodies[source]
    elif len(candidates) > 1:
        raise ValueError("Conflito entre regras editadas; escolha --source explicitamente")
    else:
        canonical = next(iter(candidates), next(iter(bodies.values())))
    if not canonical.strip():
        raise ValueError("Regra compartilhada vazia; aguardando conteúdo válido")
    ignore = "\n".join(line for line in (ROOT / ".gitignore").read_text(encoding="utf-8").splitlines()
                       if not line.startswith(IGNORE_MARK)).rstrip() + "\n"
    extras = {p.relative_to(ROOT).as_posix(): extra_digest(p)
              for p in sorted((ROOT / ".cursor").rglob("*"))
              if p.is_file() and p.relative_to(ROOT).as_posix() not in RULES + [".cursor/sync-state.json"]}
    revision = digest(canonical + ignore + json.dumps(extras, sort_keys=True))[:16]
    additional = []
    for name in extras:
        if name.startswith(".cursor/rules/") and Path(name).suffix in {".mdc", ".md"}:
            additional.append(f"### {name}\n\n{body(ROOT / name)}")
    appendix = (f"\n{EXTRA_START}\n## Regras adicionais do Cursor\n\n"
                + "\n".join(additional) + f"\n{EXTRA_END}\n") if additional else ""
    expected = {name: (FRONT if name.endswith(".mdc") else "") + canonical + appendix + f"\n{MARK}{revision} -->\n" for name in RULES}
    expected[".gitignore"] = ignore + f"\n{IGNORE_MARK}{revision}\n"
    expected[".cursor/sync-state.json"] = json.dumps({"body": digest(canonical), "revision": revision, "extras": extras}, indent=2) + "\n"
    stale = [name for name, value in expected.items() if not (ROOT / name).exists() or (ROOT / name).read_text(encoding="utf-8") != value]
    if check and stale:
        raise ValueError("Sincronização pendente: " + ", ".join(stale))
    if not check:
        for name in stale:
            path = ROOT / name
            path.parent.mkdir(parents=True, exist_ok=True)
            temporary = path.with_name(path.name + f".{os.getpid()}.tmp")
            temporary.write_text(expected[name], encoding="utf-8", newline="\n")
            os.replace(temporary, path)
    return stale


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--watch", action="store_true")
    parser.add_argument("--source", choices=RULES)
    args = parser.parse_args()
    while True:
        try:
            changed = sync(args.check, args.source)
            if changed:
                print("Sincronizado: " + ", ".join(changed), flush=True)
        except (ValueError, OSError) as error:
            if not args.watch:
                parser.exit(1, str(error) + "\n")
            print(str(error), flush=True)
        if not args.watch:
            break
        time.sleep(0.5)
