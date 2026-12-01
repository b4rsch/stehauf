//! Tray app (StatusNotifierItem, works with the Waybar tray module).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitCode, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use ksni::blocking::TrayMethods;
use ksni::menu::StandardItem;
use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM, SIGUSR1, SIGUSR2};
use signal_hook::iterator::Signals;
use zbus::zvariant::Value;

use crate::core::{Announcement, Durations, Phase, Session, describe, short_remaining};
use crate::{icon, runtime};

fn now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

enum TrayCmd {
    Start,
    Stop,
    Quit,
}

struct StehaufTray {
    session: Session,
    commands: Sender<TrayCmd>,
}

impl ksni::Tray for StehaufTray {
    fn id(&self) -> String {
        "stehauf".into()
    }

    fn title(&self) -> String {
        "stehauf".into()
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        let status = self.session.status(now());
        let label = match status.phase {
            Phase::Idle => "▶".to_string(),
            Phase::Done => "✓".to_string(),
            _ => short_remaining(status.remaining),
        };
        vec![ksni::Icon {
            width: icon::SIZE as i32,
            height: icon::SIZE as i32,
            data: icon::render(status.phase, &label),
        }]
    }

    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip {
            title: format!("stehauf: {}", describe(&self.session.status(now()))),
            ..Default::default()
        }
    }

    /// Left click starts a round, but never interrupts a running one.
    fn activate(&mut self, _x: i32, _y: i32) {
        if !self.session.status(now()).phase.is_running() {
            self.session.start(now());
        }
    }

    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        let running = self.session.status(now()).phase.is_running();
        vec![
            StandardItem {
                label: if running { "Neu starten" } else { "Start" }.into(),
                activate: Box::new(|t: &mut Self| t.session.start(now())),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Stopp".into(),
                enabled: running,
                activate: Box::new(|t: &mut Self| t.session.stop()),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Beenden".into(),
                activate: Box::new(|t: &mut Self| {
                    let _ = t.commands.send(TrayCmd::Quit);
                }),
                ..Default::default()
            }
            .into(),
        ]
    }
}

struct Notifier {
    conn: Option<zbus::blocking::Connection>,
}

impl Notifier {
    fn new() -> Self {
        let conn = zbus::blocking::Connection::session()
            .inspect_err(|e| eprintln!("stehauf: keine D-Bus-Session für Meldungen: {e}"))
            .ok();
        Self { conn }
    }

    fn send(&self, a: &Announcement) {
        let sent = self.conn.as_ref().map(|conn| {
            let hints = HashMap::from([("urgency", Value::from(if a.urgent { 2u8 } else { 1u8 }))]);
            conn.call_method(
                Some("org.freedesktop.Notifications"),
                "/org/freedesktop/Notifications",
                Some("org.freedesktop.Notifications"),
                "Notify",
                &(
                    "stehauf",
                    0u32,
                    "",
                    a.title,
                    a.body.as_str(),
                    Vec::<&str>::new(),
                    hints,
                    -1i32,
                ),
            )
        });
        if !matches!(sent, Some(Ok(_))) {
            if let Some(Err(e)) = sent {
                eprintln!("stehauf: Meldung fehlgeschlagen: {e}");
            }
            eprintln!("{}: {}", a.title, a.body);
        }
        ring(sounds_for(a.phase));
    }
}

/// The sounds that can be played.
#[derive(Clone, Copy)]
pub enum Sound {
    /// Plays before the horn when it is time to stand up.
    StandIntro,
    Horn,
}

impl Sound {
    /// $STEHAUF_STAND_INTRO / $STEHAUF_SOUND, else the built-in synthesized sound.
    fn path(self) -> Option<PathBuf> {
        let (var, name, render): (_, _, fn() -> Vec<u8>) = match self {
            Sound::StandIntro => ("STEHAUF_STAND_INTRO", "chant", crate::chant::wav),
            Sound::Horn => ("STEHAUF_SOUND", "horn", crate::horn::wav),
        };
        if let Some(custom) = std::env::var_os(var) {
            return Some(custom.into());
        }
        runtime::sound_file(name, render)
            .inspect_err(|e| eprintln!("stehauf: Sounddatei nicht schreibbar: {e}"))
            .ok()
    }
}

fn sounds_for(phase: Phase) -> &'static [Sound] {
    match phase {
        Phase::Stand => &[Sound::StandIntro, Sound::Horn],
        Phase::Walk => &[Sound::Horn],
        _ => &[],
    }
}

/// Plays the sounds one after another in the background.
fn ring(sounds: &'static [Sound]) {
    if !sounds.is_empty() {
        std::thread::spawn(move || {
            for &sound in sounds {
                play_blocking(sound);
            }
        });
    }
}

/// Plays a sound and waits until it has finished.
pub fn play_blocking(sound: Sound) -> bool {
    sound
        .path()
        .and_then(|path| spawn_player(&path))
        .and_then(|mut child| child.wait().ok())
        .is_some_and(|status| status.success())
}

fn spawn_player(sound: &Path) -> Option<Child> {
    ["pw-play", "paplay"].into_iter().find_map(|player| {
        Command::new(player)
            .arg(sound)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .ok()
    })
}

pub fn run(durations: Durations) -> ExitCode {
    if let Some(pid) = runtime::running_pid() {
        eprintln!("stehauf läuft bereits (PID {pid}).");
        return ExitCode::FAILURE;
    }

    let (tx, rx) = mpsc::channel();

    let mut signals = match Signals::new([SIGUSR1, SIGUSR2, SIGTERM, SIGINT, SIGHUP]) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("stehauf: Signale nicht registrierbar: {e}");
            return ExitCode::FAILURE;
        }
    };
    let signal_tx = tx.clone();
    std::thread::spawn(move || {
        for sig in signals.forever() {
            let cmd = match sig {
                SIGUSR1 => TrayCmd::Start,
                SIGUSR2 => TrayCmd::Stop,
                _ => TrayCmd::Quit,
            };
            if signal_tx.send(cmd).is_err() {
                break;
            }
        }
    });

    let tray = StehaufTray {
        session: Session::new(durations),
        commands: tx,
    };
    let handle = match tray.spawn() {
        Ok(h) => h,
        Err(e) => {
            eprintln!("stehauf: Tray-Icon nicht registrierbar: {e}");
            return ExitCode::FAILURE;
        }
    };

    if let Err(e) = runtime::write_pid() {
        eprintln!("stehauf: PID-Datei nicht schreibbar: {e}");
    }
    let notifier = Notifier::new();

    loop {
        match rx.recv_timeout(Duration::from_secs(1)) {
            Ok(TrayCmd::Start) => {
                handle.update(|t| t.session.start(now()));
            }
            Ok(TrayCmd::Stop) => {
                handle.update(|t| t.session.stop());
            }
            Ok(TrayCmd::Quit) | Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => {}
        }

        // update() also tells the tray host to re-read icon and tooltip.
        let Some((announcement, status)) = handle.update(|t| {
            let now = now();
            (t.session.tick(now), t.session.status(now))
        }) else {
            break;
        };
        if let Some(a) = announcement {
            notifier.send(&a);
        }
        if let Err(e) = runtime::write_status(&status) {
            eprintln!("stehauf: Status nicht schreibbar: {e}");
        }
    }

    runtime::cleanup();
    handle.shutdown().wait();
    ExitCode::SUCCESS
}
