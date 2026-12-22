//! `ward telemetry`: shows and changes the answer, and sends the event another process handed over.

use super::args::TelemetryArgs;
use super::emit;
use crate::application::agent::Console;
use crate::application::telemetry::{Status, Telemetry, Unavailable};
use crate::domain::telemetry::Consent;
use std::io::Write;

const OK: i32 = 0;
const ERROR: i32 = 2;

pub fn run(command: TelemetryArgs, telemetry: &Telemetry, console: &dyn Console, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    match command {
        TelemetryArgs::Status => {
            emit(out, &status_text(telemetry.status()));
            OK
        }
        TelemetryArgs::On => changed(telemetry.answer(true), "Telemetry is on. `ward telemetry off` turns it off.\n", out, err),
        TelemetryArgs::Off => changed(telemetry.turn_off(), "Telemetry is off. The installation id is deleted.\n", out, err),
        TelemetryArgs::Send => {
            console.read_line().iter().for_each(|line| telemetry.forward(line));
            OK
        }
    }
}

fn changed(outcome: Result<(), String>, message: &str, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    match outcome {
        Ok(()) => {
            emit(out, message);
            OK
        }
        Err(why) => {
            emit(err, &format!("ward: {why}\n"));
            ERROR
        }
    }
}

fn status_text(status: Result<Status, Unavailable>) -> String {
    let status = match status {
        Ok(status) => status,
        Err(why) => return format!("{}\n", why.message()),
    };
    let mut text = match status.consent {
        Consent::Granted(id) => format!("Telemetry: on\nInstallation id: {id}\n"),
        Consent::Declined => "Telemetry: off\n".to_owned(),
        Consent::Unanswered => "Telemetry: off (never asked)\n".to_owned(),
    };
    status.turned_off_by.iter().for_each(|name| text.push_str(&format!("Nothing is sent now: {name} is set.\n")));
    text
}
