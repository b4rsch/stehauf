//! Timer logic without any UI: sit -> stand -> walk -> done.
//!
//! All state is derived from the start timestamp (wall clock), so the timer
//! stays correct across suspend/resume and missed ticks.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Idle,
    Sit,
    Stand,
    Walk,
    Done,
}

impl Phase {
    pub fn id(self) -> &'static str {
        match self {
            Phase::Idle => "idle",
            Phase::Sit => "sit",
            Phase::Stand => "stand",
            Phase::Walk => "walk",
            Phase::Done => "done",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Phase::Idle => "Bereit",
            Phase::Sit => "Sitzen",
            Phase::Stand => "Stehen",
            Phase::Walk => "Gehen",
            Phase::Done => "Fertig",
        }
    }

    pub fn is_running(self) -> bool {
        matches!(self, Phase::Sit | Phase::Stand | Phase::Walk)
    }
}

/// Phase lengths in seconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Durations {
    pub sit: f64,
    pub stand: f64,
    pub walk: f64,
}

impl Default for Durations {
    fn default() -> Self {
        Self::from_minutes(40.0, 15.0, 5.0)
    }
}

impl Durations {
    pub fn from_minutes(sit: f64, stand: f64, walk: f64) -> Self {
        Self {
            sit: sit * 60.0,
            stand: stand * 60.0,
            walk: walk * 60.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Status {
    pub phase: Phase,
    /// Seconds left in the current phase, 0 for Idle/Done.
    pub remaining: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Announcement {
    pub phase: Phase,
    pub title: &'static str,
    pub body: String,
    pub urgent: bool,
}

pub fn fmt_minutes(seconds: f64) -> String {
    let minutes = seconds / 60.0;
    if minutes == 1.0 {
        "1 Minute".to_string()
    } else {
        format!("{minutes} Minuten")
    }
}

pub fn announcement_for(phase: Phase, d: &Durations) -> Option<Announcement> {
    let (title, body, urgent) = match phase {
        Phase::Stand => (
            "Aufstehen!",
            format!(
                "{} gesessen. Jetzt {} stehen.",
                fmt_minutes(d.sit),
                fmt_minutes(d.stand)
            ),
            true,
        ),
        Phase::Walk => (
            "Los, gehen!",
            format!("Jetzt {} gehen.", fmt_minutes(d.walk)),
            true,
        ),
        Phase::Done => (
            "Runde geschafft",
            "Starte den Timer neu, wenn du dich wieder hinsetzt.".to_string(),
            false,
        ),
        Phase::Idle | Phase::Sit => return None,
    };
    Some(Announcement {
        phase,
        title,
        body,
        urgent,
    })
}

#[derive(Debug, Clone)]
pub struct Session {
    pub durations: Durations,
    started_at: Option<f64>,
    last_phase: Phase,
}

impl Session {
    pub fn new(durations: Durations) -> Self {
        Self {
            durations,
            started_at: None,
            last_phase: Phase::Idle,
        }
    }

    /// Start, or restart from the beginning of the sit phase.
    pub fn start(&mut self, now: f64) {
        self.started_at = Some(now);
        self.last_phase = Phase::Sit;
    }

    pub fn stop(&mut self) {
        self.started_at = None;
        self.last_phase = Phase::Idle;
    }

    pub fn status(&self, now: f64) -> Status {
        let Some(started_at) = self.started_at else {
            return Status {
                phase: Phase::Idle,
                remaining: 0.0,
            };
        };
        let elapsed = (now - started_at).max(0.0);
        let d = &self.durations;
        let mut boundary = 0.0;
        for (phase, length) in [
            (Phase::Sit, d.sit),
            (Phase::Stand, d.stand),
            (Phase::Walk, d.walk),
        ] {
            boundary += length;
            if elapsed < boundary {
                return Status {
                    phase,
                    remaining: boundary - elapsed,
                };
            }
        }
        Status {
            phase: Phase::Done,
            remaining: 0.0,
        }
    }

    /// Returns an announcement when a new phase was entered since the last tick.
    ///
    /// If several phases were skipped at once (e.g. after suspend), only the
    /// latest one is announced.
    pub fn tick(&mut self, now: f64) -> Option<Announcement> {
        let phase = self.status(now).phase;
        if phase == self.last_phase {
            return None;
        }
        self.last_phase = phase;
        announcement_for(phase, &self.durations)
    }
}

/// Compact remaining time for the tray icon: minutes, or seconds under one minute.
pub fn short_remaining(seconds: f64) -> String {
    let secs = seconds.ceil() as u64;
    if secs >= 60 {
        secs.div_ceil(60).to_string()
    } else {
        format!("{secs}s")
    }
}

pub fn clock_remaining(seconds: f64) -> String {
    let total = seconds.ceil() as u64;
    format!("{:02}:{:02}", total / 60, total % 60)
}

pub fn describe(status: &Status) -> String {
    if status.phase.is_running() {
        format!(
            "{} – noch {}",
            status.phase.label(),
            clock_remaining(status.remaining)
        )
    } else {
        format!("{} – zum Starten klicken", status.phase.label())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: f64 = 60.0;

    fn session() -> Session {
        Session::new(Durations::default())
    }

    #[test]
    fn idle_until_started() {
        let mut s = session();
        assert_eq!(s.status(1000.0).phase, Phase::Idle);
        assert_eq!(s.tick(1000.0), None);
    }

    #[test]
    fn phase_sequence() {
        let mut s = session();
        s.start(0.0);
        assert_eq!(s.status(0.0).phase, Phase::Sit);
        assert_eq!(s.status(0.0).remaining, 40.0 * MIN);
        assert_eq!(s.status(40.0 * MIN - 1.0).phase, Phase::Sit);
        assert_eq!(s.status(40.0 * MIN).phase, Phase::Stand);
        assert_eq!(s.status(55.0 * MIN - 1.0).phase, Phase::Stand);
        assert_eq!(s.status(55.0 * MIN).phase, Phase::Walk);
        assert_eq!(s.status(60.0 * MIN - 1.0).phase, Phase::Walk);
        assert_eq!(s.status(60.0 * MIN).phase, Phase::Done);
    }

    #[test]
    fn announcements_fire_once_per_phase() {
        let mut s = session();
        s.start(0.0);
        assert_eq!(s.tick(10.0), None);

        let a = s.tick(40.0 * MIN).unwrap();
        assert_eq!(a.phase, Phase::Stand);
        assert!(a.urgent);
        assert_eq!(a.body, "40 Minuten gesessen. Jetzt 15 Minuten stehen.");
        assert_eq!(s.tick(41.0 * MIN), None);

        let a = s.tick(55.0 * MIN).unwrap();
        assert_eq!(a.phase, Phase::Walk);
        assert!(a.urgent);
        assert_eq!(a.body, "Jetzt 5 Minuten gehen.");

        let a = s.tick(60.0 * MIN).unwrap();
        assert_eq!(a.phase, Phase::Done);
        assert!(!a.urgent);
        assert_eq!(s.tick(70.0 * MIN), None);
    }

    #[test]
    fn skipped_phases_announce_latest_only() {
        let mut s = session();
        s.start(0.0);
        // e.g. laptop was suspended through the stand phase
        assert_eq!(s.tick(56.0 * MIN).unwrap().phase, Phase::Walk);
    }

    #[test]
    fn restart_after_done() {
        let mut s = session();
        s.start(0.0);
        s.tick(61.0 * MIN);
        s.start(100.0 * MIN);
        assert_eq!(s.status(100.0 * MIN).phase, Phase::Sit);
        assert_eq!(s.tick(101.0 * MIN), None);
        assert_eq!(s.tick(140.0 * MIN).unwrap().phase, Phase::Stand);
    }

    #[test]
    fn stop_resets_to_idle() {
        let mut s = session();
        s.start(0.0);
        s.stop();
        assert_eq!(s.status(10.0).phase, Phase::Idle);
        assert_eq!(s.tick(50.0 * MIN), None);
    }

    #[test]
    fn custom_durations_in_messages() {
        let mut s = Session::new(Durations::from_minutes(0.5, 1.0, 2.0));
        s.start(0.0);
        assert_eq!(
            s.tick(30.0).unwrap().body,
            "0.5 Minuten gesessen. Jetzt 1 Minute stehen."
        );
        assert_eq!(s.tick(90.0).unwrap().body, "Jetzt 2 Minuten gehen.");
    }

    #[test]
    fn formatting() {
        assert_eq!(short_remaining(40.0 * MIN), "40");
        assert_eq!(short_remaining(61.0), "2");
        assert_eq!(short_remaining(59.2), "1");
        assert_eq!(short_remaining(42.3), "43s");
        assert_eq!(clock_remaining(39.0 * MIN + 5.5), "39:06");

        let mut s = session();
        assert_eq!(describe(&s.status(0.0)), "Bereit – zum Starten klicken");
        s.start(0.0);
        assert_eq!(describe(&s.status(0.0)), "Sitzen – noch 40:00");
    }
}
