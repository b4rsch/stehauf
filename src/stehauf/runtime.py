"""Files in $XDG_RUNTIME_DIR shared between the tray app and the CLI."""

from __future__ import annotations

import json
import os
from pathlib import Path

from .core import PHASE_LABEL, Phase, Status, clock_remaining, describe


def runtime_dir() -> Path:
    base = os.environ.get("XDG_RUNTIME_DIR") or f"/tmp/stehauf-{os.getuid()}"
    path = Path(base) / "stehauf"
    path.mkdir(mode=0o700, parents=True, exist_ok=True)
    return path


def pid_file() -> Path:
    return runtime_dir() / "pid"


def status_file() -> Path:
    return runtime_dir() / "status.json"


def running_pid() -> int | None:
    try:
        pid = int(pid_file().read_text().strip())
    except (OSError, ValueError):
        return None
    try:
        os.kill(pid, 0)
    except ProcessLookupError:
        return None
    except PermissionError:
        pass
    return pid


def write_pid() -> None:
    pid_file().write_text(str(os.getpid()))


def cleanup() -> None:
    for path in (pid_file(), status_file()):
        path.unlink(missing_ok=True)


def waybar_json(status: Status) -> dict:
    """Waybar custom module payload (return-type: json)."""
    if status.phase in (Phase.SIT, Phase.STAND, Phase.WALK):
        text = f"{PHASE_LABEL[status.phase]} {clock_remaining(status.remaining)}"
    else:
        text = PHASE_LABEL[status.phase]
    return {
        "text": text,
        "tooltip": describe(status),
        "class": status.phase.value,
        "alt": status.phase.value,
    }


def write_status(status: Status) -> None:
    tmp = status_file().with_suffix(".tmp")
    tmp.write_text(json.dumps(waybar_json(status)))
    tmp.replace(status_file())


def read_status() -> dict:
    if running_pid() is None:
        return {"text": "", "tooltip": "stehauf läuft nicht", "class": "stopped", "alt": "stopped"}
    try:
        return json.loads(status_file().read_text())
    except (OSError, ValueError):
        return {"text": "…", "tooltip": "stehauf startet", "class": "idle", "alt": "idle"}
