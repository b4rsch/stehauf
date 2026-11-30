from stehauf.core import (
    Durations,
    Phase,
    Session,
    clock_remaining,
    describe,
    short_remaining,
)

D = Durations()  # 40 / 15 / 5 minutes
MIN = 60


def test_idle_until_started():
    s = Session(D)
    assert s.status(1000).phase is Phase.IDLE
    assert s.tick(1000) is None


def test_phase_sequence():
    s = Session(D)
    s.start(0)
    assert s.status(0).phase is Phase.SIT
    assert s.status(0).remaining == 40 * MIN
    assert s.status(40 * MIN - 1).phase is Phase.SIT
    assert s.status(40 * MIN).phase is Phase.STAND
    assert s.status(55 * MIN - 1).phase is Phase.STAND
    assert s.status(55 * MIN).phase is Phase.WALK
    assert s.status(60 * MIN - 1).phase is Phase.WALK
    assert s.status(60 * MIN).phase is Phase.DONE


def test_announcements_fire_once_per_phase():
    s = Session(D)
    s.start(0)
    assert s.tick(10) is None
    a = s.tick(40 * MIN)
    assert a is not None and a.phase is Phase.STAND and a.urgent
    assert "stehen" in a.body
    assert s.tick(41 * MIN) is None
    a = s.tick(55 * MIN)
    assert a is not None and a.phase is Phase.WALK and a.urgent
    assert "5 Minuten gehen" in a.body
    a = s.tick(60 * MIN)
    assert a is not None and a.phase is Phase.DONE and not a.urgent
    assert s.tick(70 * MIN) is None


def test_skipped_phases_announce_latest_only():
    s = Session(D)
    s.start(0)
    a = s.tick(56 * MIN)  # e.g. laptop was suspended through the stand phase
    assert a is not None and a.phase is Phase.WALK


def test_restart_after_done():
    s = Session(D)
    s.start(0)
    s.tick(61 * MIN)
    s.start(100 * MIN)
    assert s.status(100 * MIN).phase is Phase.SIT
    assert s.tick(101 * MIN) is None
    assert s.tick(140 * MIN).phase is Phase.STAND


def test_stop_resets_to_idle():
    s = Session(D)
    s.start(0)
    s.stop()
    assert s.status(10).phase is Phase.IDLE
    assert s.tick(50 * MIN) is None


def test_custom_durations_in_messages():
    s = Session(Durations.from_minutes(0.5, 1, 2))
    s.start(0)
    assert s.tick(30).body == "0.5 Minuten gesessen. Jetzt 1 Minute stehen."
    assert s.tick(90).body == "Jetzt 2 Minuten gehen."


def test_formatting():
    assert short_remaining(40 * MIN) == "40"
    assert short_remaining(61) == "2"
    assert short_remaining(59.2) == "60s"
    assert clock_remaining(39 * MIN + 5.5) == "39:06"
    s = Session(D)
    assert describe(s.status(0)).startswith("Bereit")
    s.start(0)
    assert describe(s.status(0)) == "Sitzen – noch 40:00"
