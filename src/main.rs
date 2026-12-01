mod chant;
mod core;
mod dsp;
mod horn;
mod icon;
mod runtime;
mod tray;

use std::io::Write;
use std::process::ExitCode;
use std::time::Duration;

use clap::{Parser, Subcommand};

use crate::core::Durations;

/// Steh-Timer: sitzen, aufstehen, gehen.
#[derive(Parser)]
#[command(name = "stehauf", version)]
struct Cli {
    #[command(subcommand)]
    command: Option<Cmd>,

    /// Sitzphase in Minuten
    #[arg(long, global = true, default_value_t = 40.0, value_name = "MIN", value_parser = positive_minutes)]
    sit: f64,

    /// Stehphase in Minuten
    #[arg(long, global = true, default_value_t = 15.0, value_name = "MIN", value_parser = positive_minutes)]
    stand: f64,

    /// Gehphase in Minuten
    #[arg(long, global = true, default_value_t = 5.0, value_name = "MIN", value_parser = positive_minutes)]
    walk: f64,
}

#[derive(Subcommand)]
enum Cmd {
    /// Tray-App starten (Standard)
    Tray,
    /// Laufende App (neu) starten lassen
    Start,
    /// Laufende Runde abbrechen
    Stop,
    /// Status einmal als JSON ausgeben
    Status,
    /// Status jede Sekunde als JSON (Waybar custom module)
    Waybar,
    /// Hornstoß einmal abspielen
    Horn,
    /// Mönchsgesang (Auftakt zum Aufstehen) einmal abspielen
    Chant,
}

fn positive_minutes(s: &str) -> Result<f64, String> {
    let minutes: f64 = s.parse().map_err(|_| format!("keine Zahl: {s}"))?;
    if minutes.is_finite() && minutes > 0.0 {
        Ok(minutes)
    } else {
        Err("muss größer als 0 sein".into())
    }
}

fn send(signal: libc::c_int) -> ExitCode {
    let Some(pid) = runtime::running_pid() else {
        eprintln!("stehauf läuft nicht.");
        return ExitCode::FAILURE;
    };
    if unsafe { libc::kill(pid, signal) } != 0 {
        eprintln!(
            "stehauf: Signal fehlgeschlagen: {}",
            std::io::Error::last_os_error()
        );
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn play(sound: tray::Sound) -> ExitCode {
    if tray::play_blocking(sound) {
        ExitCode::SUCCESS
    } else {
        eprintln!("stehauf: Abspielen fehlgeschlagen (pw-play/paplay vorhanden?)");
        ExitCode::FAILURE
    }
}

fn watch() -> ExitCode {
    let mut out = std::io::stdout().lock();
    while writeln!(out, "{}", runtime::read_status())
        .and_then(|_| out.flush())
        .is_ok()
    {
        std::thread::sleep(Duration::from_secs(1));
    }
    ExitCode::SUCCESS
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match cli.command.unwrap_or(Cmd::Tray) {
        Cmd::Tray => tray::run(Durations::from_minutes(cli.sit, cli.stand, cli.walk)),
        Cmd::Start => send(libc::SIGUSR1),
        Cmd::Stop => send(libc::SIGUSR2),
        Cmd::Status => {
            println!("{}", runtime::read_status());
            ExitCode::SUCCESS
        }
        Cmd::Waybar => watch(),
        Cmd::Horn => play(tray::Sound::Horn),
        Cmd::Chant => play(tray::Sound::StandIntro),
    }
}
