"""System tray app (StatusNotifierItem, works with the Waybar tray module)."""

from __future__ import annotations

import os
import shutil
import signal
import subprocess
import sys
import time

from PyQt6.QtCore import QRectF, Qt, QTimer
from PyQt6.QtGui import QAction, QColor, QFont, QIcon, QPainter, QPixmap
from PyQt6.QtWidgets import QApplication, QMenu, QSystemTrayIcon

from . import runtime
from .core import Announcement, Durations, Phase, Session, describe, short_remaining

COLORS = {
    Phase.IDLE: "#6b7280",
    Phase.SIT: "#2563eb",
    Phase.STAND: "#d97706",
    Phase.WALK: "#16a34a",
    Phase.DONE: "#16a34a",
}


def render_icon(phase: Phase, label: str) -> QIcon:
    size = 64
    pix = QPixmap(size, size)
    pix.fill(Qt.GlobalColor.transparent)
    p = QPainter(pix)
    p.setRenderHint(QPainter.RenderHint.Antialiasing)
    p.setPen(Qt.PenStyle.NoPen)
    p.setBrush(QColor(COLORS[phase]))
    p.drawEllipse(2, 2, size - 4, size - 4)
    p.setPen(QColor("white"))
    font = QFont()
    font.setBold(True)
    font.setPixelSize(30 if len(label) <= 2 else 22)
    p.setFont(font)
    p.drawText(QRectF(0, 0, size, size), Qt.AlignmentFlag.AlignCenter, label)
    p.end()
    return QIcon(pix)


def notify(a: Announcement) -> None:
    if shutil.which("notify-send"):
        subprocess.Popen(
            [
                "notify-send",
                "--app-name=stehauf",
                f"--urgency={'critical' if a.urgent else 'normal'}",
                a.title,
                a.body,
            ]
        )
    else:
        print(f"{a.title}: {a.body}", file=sys.stderr)
    if a.urgent:
        ring()


def ring() -> None:
    sound = os.environ.get("STEHAUF_SOUND")
    if not sound or not os.path.exists(sound):
        return
    for player in ("pw-play", "paplay"):
        if shutil.which(player):
            subprocess.Popen([player, sound], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            return


class TrayApp:
    def __init__(self, durations: Durations) -> None:
        self.session = Session(durations)
        self.pending: list[str] = []

        self.tray = QSystemTrayIcon()
        self.tray.activated.connect(self._on_activated)

        menu = QMenu()
        self.start_action = QAction("Start")
        self.start_action.triggered.connect(self.start)
        self.stop_action = QAction("Stopp")
        self.stop_action.triggered.connect(self.stop)
        quit_action = QAction("Beenden")
        quit_action.triggered.connect(QApplication.quit)
        for action in (self.start_action, self.stop_action, quit_action):
            menu.addAction(action)
        self.menu = menu
        self.quit_action = quit_action
        self.tray.setContextMenu(menu)

        self.timer = QTimer()
        self.timer.timeout.connect(self.update)
        self.timer.start(1000)

        signal.signal(signal.SIGUSR1, lambda *_: self.pending.append("start"))
        signal.signal(signal.SIGUSR2, lambda *_: self.pending.append("stop"))
        signal.signal(signal.SIGTERM, lambda *_: QApplication.quit())
        signal.signal(signal.SIGINT, lambda *_: QApplication.quit())

        self.update()
        self.tray.show()

    def _on_activated(self, reason: QSystemTrayIcon.ActivationReason) -> None:
        if reason is QSystemTrayIcon.ActivationReason.Trigger:
            if self.session.status(time.time()).phase in (Phase.IDLE, Phase.DONE):
                self.start()

    def start(self) -> None:
        self.session.start(time.time())
        self.update()

    def stop(self) -> None:
        self.session.stop()
        self.update()

    def update(self) -> None:
        # Signals only queue work; it is applied here on the Qt event loop.
        while self.pending:
            if self.pending.pop(0) == "start":
                self.session.start(time.time())
            else:
                self.session.stop()

        now = time.time()
        announcement = self.session.tick(now)
        if announcement:
            notify(announcement)

        status = self.session.status(now)
        running = status.phase in (Phase.SIT, Phase.STAND, Phase.WALK)
        label = short_remaining(status.remaining) if running else ("✓" if status.phase is Phase.DONE else "▶")
        self.tray.setIcon(render_icon(status.phase, label))
        self.tray.setToolTip(f"stehauf: {describe(status)}")
        self.start_action.setText("Neu starten" if running else "Start")
        self.stop_action.setEnabled(running)
        runtime.write_status(status)


def run(durations: Durations) -> int:
    other = runtime.running_pid()
    if other is not None:
        print(f"stehauf läuft bereits (PID {other}).", file=sys.stderr)
        return 1

    app = QApplication(sys.argv)
    app.setApplicationName("stehauf")
    app.setDesktopFileName("stehauf")
    app.setQuitOnLastWindowClosed(False)

    if not QSystemTrayIcon.isSystemTrayAvailable():
        print("Kein System-Tray gefunden (StatusNotifierWatcher fehlt).", file=sys.stderr)
        return 1

    runtime.write_pid()
    try:
        _tray = TrayApp(durations)
        return app.exec()
    finally:
        runtime.cleanup()
