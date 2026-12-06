"""Start the editor's in-process MCP stdio endpoint and query bounded state."""
import argparse
import json
from pathlib import Path
import subprocess


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--project", type=Path, required=True)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[1]
    executable = root / "target/debug/tdark-editor.exe"
    command = [str(executable), "--project", str(args.project.resolve()), "--mcp", "--mcp-stdio"]
    requests = [
        {"id": 1, "method": "initialize", "params": {"protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": {"name": "tdark-smoke", "version": "1"}}},
        {"method": "notifications/initialized"},
        {"id": 2, "method": "tools/list"},
        {"id": 3, "method": "tools/call", "params": {"name": "engine_status", "arguments": {}}},
        {"id": 4, "method": "tools/call", "params": {"name": "scene_entities", "arguments": {"limit": 3}}},
        {"id": 5, "method": "tools/call", "params": {"name": "scene_entities", "arguments": {"limit": 101}}},
    ]
    payload = "".join(json.dumps({"jsonrpc": "2.0", **request}) + "\n" for request in requests)
    process = subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                               stderr=subprocess.PIPE, text=True,
                               creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
    try:
        stdout, stderr = process.communicate(payload, timeout=30)
    except subprocess.TimeoutExpired:
        process.terminate()
        stdout, stderr = process.communicate(timeout=10)
    if process.returncode not in (0, 1):
        raise SystemExit(stderr)
    responses = {value["id"]: value for line in stdout.splitlines()
                 if line.lstrip().startswith("{")
                 for value in [json.loads(line)] if "id" in value}
    assert responses[1]["result"]["protocolVersion"] == "2025-11-25"
    status = responses[3]["result"]
    assert not status["isError"], status
    entities = responses[4]["result"]
    assert not entities["isError"], entities
    assert len(entities["structuredContent"]["entities"]) <= 3
    assert responses[5]["error"]["code"] == -32602
    print(json.dumps({"mcp": "in-process-editor", "tools": [tool["name"] for tool in responses[2]["result"]["tools"]],
                      "status": status["structuredContent"], "pagination": "ok", "invalid_arguments": "rejected"}, indent=2, ensure_ascii=False))


if __name__ == "__main__":
    main()
