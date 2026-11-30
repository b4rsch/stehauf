"""Timer logic without any UI: sit -> stand -> walk -> done.

All state is derived from the start timestamp, so the timer stays correct
across suspend/resume and missed ticks.
"""

from __future__ import annotations

import math
from dataclasses import dataclass
from enum import Enum


class Phase(Enum):
    IDLE = "idle"
    SIT = "sit"
    STAND = "stand"
    WALK = "walk"
    DONE = "done"


@dataclass(frozen=True)
class Durations:
    """Phase lengths in seconds."""

    sit: float = 40 * 60
    stand: float = 15 * 60
    walk: float = 5 * 60

    @classmethod
    def from_minutes(cls, sit: float, stand: float, walk: float) -> Durations:
        return cls(sit * 60, stand * 60, walk * 60)


@dataclass(frozen=True)
class Status:
    phase: Phase
    remaining: float  # seconds left in the current phase, 0 for IDLE/DONE


@dataclass(frozen=True)
class Announcement:
    phase: Phase
    title: str
    body: str
    urgent: bool


def fmt_minutes(seconds: float) -> str:
    minutes = seconds / 60
    if minutes == int(minutes):
        return f"{int(minutes)} Minuten" if minutes != 1 else "1 Minute"
    return f"{minutes:g} Minuten"


def announcement_for(phase: Phase, d: Durations) -> Announcement | None:
    if phase is Phase.STAND:
        return Announcement(
            phase,
            "Aufstehen!",
            f"{fmt_minutes(d.sit)} gesessen. Jetzt {fmt_minutes(d.stand)} stehen.",
            urgent=True,
        )
    if phase is Phase.WALK:
        return Announcement(
            phase,
            "Los, gehen!",
            f"Jetzt {fmt_minutes(d.walk)} gehen.",
            urgent=True,
        )
    if phase is Phase.DONE:
        return Announcement(
            phase,
            "Runde geschafft",
            "Starte den Timer neu, wenn du dich wieder hinsetzt.",
            urgent=False,
        )
    return None


class Session:
    def __init__(self, durations: Durations | None = None) -> None:
        self.durations = durations or Durations()
        self._started_at: float | None = None
        self._last_phase = Phase.IDLE

    def start(self, now: float) -> None:
        """Start, or restart from the beginning of the sit phase."""
        self._started_at = now
        self._last_phase = Phase.SIT

    def stop(self) -> None:
        self._started_at = None
        self._last_phase = Phase.IDLE

    @property
    def running(self) -> bool:
        return self._started_at is not None

    def status(self, now: float) -> Status:
        if self._started_at is None:
            return Status(Phase.IDLE, 0)
        elapsed = max(0.0, now - self._started_at)
        d = self.durations
        boundary = 0.0
        for phase, length in ((Phase.SIT, d.sit), (Phase.STAND, d.stand), (Phase.WALK, d.walk)):
            boundary += length
            if elapsed < boundary:
                return Status(phase, boundary - elapsed)
        return Status(Phase.DONE, 0)

    def tick(self, now: float) -> Announcement | None:
        """Return an announcement when a new phase has been entered since the last tick.

        If several phases were skipped at once (e.g. after suspend), only the
        latest one is announced.
        """
        phase = self.status(now).phase
        if phase is self._last_phase:
            return None
        self._last_phase = phase
        return announcement_for(phase, self.durations)


def short_remaining(seconds: float) -> str:
    """Compact remaining time for the tray icon: minutes, or seconds under one minute."""
    if seconds >= 60:
        return str(math.ceil(seconds / 60))
    return f"{math.ceil(seconds)}s"


def clock_remaining(seconds: float) -> str:
    total = math.ceil(seconds)
    return f"{total // 60:02d}:{total % 60:02d}"


PHASE_LABEL = {
    Phase.IDLE: "Bereit",
    Phase.SIT: "Sitzen",
    Phase.STAND: "Stehen",
    Phase.WALK: "Gehen",
    Phase.DONE: "Fertig",
}


def describe(status: Status) -> str:
    if status.phase in (Phase.IDLE, Phase.DONE):
        return f"{PHASE_LABEL[status.phase]} – zum Starten klicken"
    return f"{PHASE_LABEL[status.phase]} – noch {clock_remaining(status.remaining)}"
