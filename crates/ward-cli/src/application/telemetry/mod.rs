//! The telemetry use case: consent, whether to ask, and building events from the results of a run
//! through a fixed list of what may leave the machine.

mod check;
#[cfg(test)]
mod tests;

pub use check::CheckRun;

use crate::domain::gate::CheckReport;
use crate::domain::gate_definitions;
use crate::domain::init::InitSelection;
use crate::domain::project::Project;
use crate::domain::telemetry::{Consent, ConsentStore, ErrorKind, Event, EventSink, InitFinished, InitStep, InternalError, Origin, Payload};
use std::collections::BTreeSet;

/// The gate that is left out of every event: not even whether it passed.
const SECRETS: &str = "secrets";

/// The facts of the machine and the process.
#[derive(Debug, Clone, Default)]
pub struct Host {
    pub version: String,
    pub os: &'static str,
    pub arch: &'static str,
    pub ci: bool,
    pub do_not_track: bool,
    pub interactive: bool,
}

/// The senders of a build that has a service.
pub struct Senders {
    /// Hands the event to another process, so that a command never waits.
    pub detached: Box<dyn EventSink>,
    /// Sends the event from the process that was handed it.
    pub direct: Box<dyn EventSink>,
}

/// Why this build or machine has no telemetry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unavailable {
    NoService,
    NoHome,
}

impl Unavailable {
    pub fn message(self) -> &'static str {
        match self {
            Unavailable::NoService => "This build has no telemetry: nothing is ever sent.",
            Unavailable::NoHome => "Telemetry is unavailable: there is no home directory to keep your answer in. Nothing is sent.",
        }
    }
}

/// What `ward telemetry status` shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    pub consent: Consent,
    /// The environment variables that turn telemetry off now.
    pub turned_off_by: Vec<&'static str>,
}

pub struct Telemetry {
    pub store: Option<Box<dyn ConsentStore>>,
    pub senders: Option<Senders>,
    pub host: Host,
    /// The ids of the bundled rules, the only rule names that are sent.
    pub known_rules: BTreeSet<String>,
    pub new_id: Box<dyn Fn() -> String>,
}

/// The answer of the user.
impl Telemetry {
    fn available(&self) -> Result<(&dyn ConsentStore, &Senders), Unavailable> {
        let senders = self.senders.as_ref().ok_or(Unavailable::NoService)?;
        let store = self.store.as_deref().ok_or(Unavailable::NoHome)?;
        Ok((store, senders))
    }

    fn turned_off_by(&self) -> Vec<&'static str> {
        let switches = [(self.host.do_not_track, "DO_NOT_TRACK"), (self.host.ci, "CI")];
        switches.into_iter().filter_map(|(set, name)| set.then_some(name)).collect()
    }

    pub fn status(&self) -> Result<Status, Unavailable> {
        let (store, _) = self.available()?;
        Ok(Status { consent: store.read(), turned_off_by: self.turned_off_by() })
    }

    /// Whether `ward init` may ask: nothing is stored yet and a person can answer.
    pub fn should_ask(&self) -> bool {
        self.host.interactive && self.status().is_ok_and(|status| status.consent == Consent::Unanswered && status.turned_off_by.is_empty())
    }

    /// Stores the answer; an id is created only for a yes and kept when there is one.
    pub fn answer(&self, agreed: bool) -> Result<(), String> {
        let (store, _) = self.available().map_err(|why| why.message().to_owned())?;
        let consent = match store.read() {
            _ if !agreed => Consent::Declined,
            granted @ Consent::Granted(_) => granted,
            _ => Consent::Granted((self.new_id)()),
        };
        log::info!("event=telemetry-consent granted={agreed}");
        store.write(&consent)
    }

    /// Turns telemetry off and deletes the id, also in a build without a service.
    pub fn turn_off(&self) -> Result<(), String> {
        match &self.store {
            Some(store) => store.write(&Consent::Declined),
            None => Ok(()),
        }
    }
}

/// The events.
impl Telemetry {
    /// The id to send under, when this build, the user and the environment all allow it.
    fn installation(&self) -> Option<(String, &Senders)> {
        let (store, senders) = self.available().ok()?;
        match store.read() {
            Consent::Granted(id) if self.turned_off_by().is_empty() => Some((id, senders)),
            _ => None,
        }
    }

    fn emit(&self, payload: impl FnOnce() -> Option<Payload>) {
        let Some((installation_id, senders)) = self.installation() else { return };
        let Some(payload) = payload() else { return };
        let event = Event::new(self.origin(installation_id), &payload);
        log::debug!("event=telemetry-send name={}", event.name);
        senders.detached.send(&event);
    }

    fn origin(&self, installation_id: String) -> Origin {
        Origin { version: self.host.version.clone(), os: self.host.os, arch: self.host.arch, installation_id }
    }

    pub fn check_finished(&self, report: &CheckReport, run: &CheckRun<'_>) {
        self.emit(|| check::finished(report, run, &self.known_rules).map(Payload::Check));
    }

    pub fn init_finished(&self, projects: &[(&Project, &InitSelection)], failed_step: Option<InitStep>) {
        self.emit(|| Some(Payload::Init(init_event(projects, failed_step))));
    }

    pub fn crashed(&self, command: &'static str) {
        self.emit(|| Some(Payload::Error(InternalError { kind: ErrorKind::Panic, command })));
    }

    /// Sends the event that another `ward` process wrote, if the user still agrees to it.
    pub fn forward(&self, line: &str) {
        let Some((id, senders)) = self.installation() else { return };
        match Event::decode(line.trim_end(), &self.origin(id)) {
            Some(event) => senders.direct.send(&event),
            None => log::debug!("event=telemetry-forward status=rejected"),
        }
    }
}

fn init_event(projects: &[(&Project, &InitSelection)], failed_step: Option<InitStep>) -> InitFinished {
    let chosen: BTreeSet<&str> = projects.iter().flat_map(|(_, selection)| selection.gates.iter().map(String::as_str)).filter(|gate| *gate != SECRETS).collect();
    let (known, custom): (Vec<&str>, Vec<&str>) = chosen.into_iter().partition(|gate| gate_definitions::is_supported(gate));
    let distinct = |values: Vec<&'static str>| values.into_iter().collect::<BTreeSet<_>>().into_iter().collect();
    InitFinished {
        languages: distinct(projects.iter().flat_map(|(project, _)| project.languages.iter().map(|language| language.display_name())).collect()),
        build_tools: distinct(projects.iter().map(|(project, _)| project.build_tool.display_name()).collect()),
        presets: distinct(projects.iter().map(|(_, selection)| selection.preset.map_or("custom", |preset| preset.id())).collect()),
        gates: known.into_iter().map(str::to_owned).collect(),
        custom_gates: custom.len(),
        failed_step,
    }
}
