"""Codex Stop hook. Keep unconfigured workspaces dependency-free."""

import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def stop(event):
    suite = ROOT / "db-assert.local.yaml"
    if not suite.exists():
        return {}
    try:
        result = subprocess.run(
            ["uv", "run", "--script", "tools/db-assert/run.py", str(suite)],
            cwd=ROOT,
            check=False,
            capture_output=True,
            text=True,
            timeout=150,
        )
        if result.returncode == 0:
            return {}
        detail = (
            result.stdout.strip()[:2000] or "Check uv and RustGrid MCP installation."
        )
    except (OSError, subprocess.TimeoutExpired):
        detail = "Could not start uv or suite exceeded 150 seconds."
    message = (
        "Database assertions failed. Investigate and report unresolved failures. "
        + detail
    )
    if event.get("stop_hook_active"):
        return {"systemMessage": message}
    return {"decision": "block", "reason": message}


if __name__ == "__main__":
    print(json.dumps(stop(json.load(sys.stdin))))
