from __future__ import annotations

import argparse
import json
import os
import signal
import sys
import time

from . import runtime
from .core import Durations

USAGE_EXAMPLES = """\
Befehle:
  stehauf                 Tray-App starten (Standard)
  stehauf start           Laufende App (neu) starten lassen
  stehauf stop            Laufende Runde abbrechen
  stehauf status          Status einmal als JSON ausgeben
  stehauf waybar          Status jede Sekunde als JSON (Waybar custom module)
"""


def positive_minutes(value: str) -> float:
    minutes = float(value)
    if minutes <= 0:
        raise argparse.ArgumentTypeError("muss größer als 0 sein")
    return minutes


def send(sig: signal.Signals) -> int:
    pid = runtime.running_pid()
    if pid is None:
        print("stehauf läuft nicht.", file=sys.stderr)
        return 1
    os.kill(pid, sig)
    return 0


def watch() -> int:
    try:
        while True:
            print(json.dumps(runtime.read_status()), flush=True)
            time.sleep(1)
    except (KeyboardInterrupt, BrokenPipeError):
        return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        prog="stehauf",
        description="Steh-Timer: sitzen, aufstehen, gehen.",
        epilog=USAGE_EXAMPLES,
        formatter_class=argparse.RawDescriptionHelpFormatter,
    )
    parser.add_argument(
        "command",
        nargs="?",
        default="tray",
        choices=["tray", "start", "stop", "status", "waybar"],
    )
    parser.add_argument("--sit", type=positive_minutes, default=40, metavar="MIN", help="Sitzphase in Minuten (40)")
    parser.add_argument("--stand", type=positive_minutes, default=15, metavar="MIN", help="Stehphase in Minuten (15)")
    parser.add_argument("--walk", type=positive_minutes, default=5, metavar="MIN", help="Gehphase in Minuten (5)")
    args = parser.parse_args(argv)

    if args.command == "start":
        return send(signal.SIGUSR1)
    if args.command == "stop":
        return send(signal.SIGUSR2)
    if args.command == "status":
        print(json.dumps(runtime.read_status()))
        return 0
    if args.command == "waybar":
        return watch()

    from .app import run

    return run(Durations.from_minutes(args.sit, args.stand, args.walk))


if __name__ == "__main__":
    sys.exit(main())
