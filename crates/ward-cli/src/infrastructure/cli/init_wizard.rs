//! The questions of `ward init`'s setup wizard, read line by line from the input as 0.12.x asks
//! them. On a terminal an invalid answer is asked again; from a pipe it ends the run.
//! On a terminal the multiple selections are raw-key menus, as in 0.12.x.

use super::emit;
use super::multi_select_menu::{self, MenuSpec};
use crate::application::agent::Console;
use crate::application::init::service::NO_INTEGRATION;
use crate::domain::agent::AGENTS;
use crate::domain::init::terminal::RawTerminal;
use crate::domain::init::{Preset, ARCHITECTURES};
use std::io::Write;

pub const NO_GATES: &str = "In non-interactive mode pass --preset or --gate, or --yes to accept defaults.";
const PROJECT_INPUT_ENDED: &str = "Input ended before the project selection. In non-interactive mode pass --project for each project to configure.";
const ARCHITECTURE_LABELS: [&str; 3] = ["Layered (controller -> service -> repository)", "Hexagonal (domain isolated from adapters)", "Clean (domain isolated from outer layers)"];

/// An answer the question rejects, asked again on a terminal.
struct Invalid(String);

/// Why a question ended: a rejected answer, or the end of the run.
enum Stop {
    Invalid(Invalid),
    Fail(String),
}

impl From<Invalid> for Stop {
    fn from(invalid: Invalid) -> Stop {
        Stop::Invalid(invalid)
    }
}

pub struct Wizard<'a> {
    console: &'a dyn Console,
    terminal: &'a dyn RawTerminal,
    asked: usize,
    known: usize,
}

/// The step counter and the primitives that ask a question and read the answer.
impl<'a> Wizard<'a> {
    pub fn new(console: &'a dyn Console, terminal: &'a dyn RawTerminal) -> Wizard<'a> {
        Wizard { console, terminal, asked: 0, known: 0 }
    }

    /// The ids of the rows a raw-key menu confirms, or `None` when the input is not a terminal.
    fn menu(&self, spec: &MenuSpec<'_>, ids: &[String], out: &mut dyn Write) -> Option<Result<Vec<String>, String>> {
        let mut session = self.terminal.open()?;
        Some(multi_select_menu::select(spec, &mut || session.read(), out).map(|rows| rows.into_iter().map(|row| ids[row].clone()).collect()))
    }

    pub fn console(&self) -> &'a dyn Console {
        self.console
    }

    pub fn terminal(&self) -> bool {
        self.console.interactive()
    }

    pub fn add_questions(&mut self, questions: usize) {
        self.known += questions;
    }

    pub fn step(&mut self, out: &mut dyn Write) {
        self.asked += 1;
        self.known = self.known.max(self.asked);
        emit(out, &format!("Step {} of {}\n", self.asked, self.known));
    }

    /// Asks `question` until it gets a valid answer on a terminal, or once from a pipe.
    fn ask<T>(&self, out: &mut dyn Write, question: impl Fn(&mut dyn Write) -> Result<T, Stop>) -> Result<T, String> {
        loop {
            match question(out) {
                Ok(answer) => return Ok(answer),
                Err(Stop::Fail(message)) => return Err(message),
                Err(Stop::Invalid(Invalid(message))) if self.terminal() => emit(out, &format!("{message}\n")),
                Err(Stop::Invalid(Invalid(message))) => return Err(message),
            }
        }
    }
}

/// The questions of `ward init`, in the order that it asks them.
impl Wizard<'_> {
    /// The preset, or `None` for a custom selection.
    pub fn preset(&self, out: &mut dyn Write) -> Result<Option<Preset>, String> {
        self.ask(out, |out| {
            emit(out, "Select quality preset: 1) standard  2) strict  3) custom\nChoose a preset [1-3, Enter=1]: ");
            let line = self.console.read_line().ok_or_else(|| Stop::Fail(format!("Input ended before the gate selection. {NO_GATES}")))?;
            match line.trim() {
                "" | "1" => Ok(Some(Preset::Standard)),
                "2" => Ok(Some(Preset::Strict)),
                "3" => Ok(None),
                _ => Err(Invalid("Invalid preset selection. Choose 1, 2, or 3.".to_owned()).into()),
            }
        })
    }

    pub fn integrations(&self, out: &mut dyn Write) -> Result<Vec<String>, String> {
        let ids: Vec<String> = std::iter::once(NO_INTEGRATION).chain(AGENTS.iter().map(|(id, _)| *id)).map(str::to_owned).collect();
        let labels: Vec<&str> = std::iter::once("No agent integration").chain(AGENTS.iter().map(|(_, label)| *label)).collect();
        let spec = MenuSpec { title: "Select agent integrations", labels: labels.iter().map(|label| (*label).to_owned()).collect(), empty_selection: "Select at least one integration, or choose none.", initial: Vec::new() };
        if let Some(chosen) = self.menu(&spec, &ids, out) {
            return chosen;
        }
        self.ask(out, |out| {
            let mut text = String::from("Select agent integrations (enter numbers separated by spaces, then press Enter):\n");
            labels.iter().enumerate().for_each(|(index, label)| text.push_str(&format!("> [ ] {}) {label}\n", index + 1)));
            text.push_str(&format!("Toggle integrations with space-separated numbers [1-{}]: ", ids.len()));
            emit(out, &text);
            let Some(line) = self.console.read_line() else {
                log::info!("event=init-optional-default question=integrations reason=end-of-input");
                return Ok(vec![NO_INTEGRATION.to_owned()]);
            };
            nonempty(toggle(&ids, &[], &line, "integration")?, "Select at least one integration, or choose 1 for none.")
        })
    }

    /// The gates, from `choices` as `(id, label)`, starting with `preselected` ticked.
    pub fn gates(&self, choices: &[(String, String)], preselected: &[String], out: &mut dyn Write) -> Result<Vec<String>, String> {
        let ids: Vec<String> = choices.iter().map(|(id, _)| id.clone()).collect();
        let spec = MenuSpec { title: "Select quality gates", labels: choices.iter().map(|(_, label)| label.clone()).collect(), empty_selection: "Select at least one quality gate.", initial: (0..ids.len()).filter(|row| preselected.contains(&ids[*row])).collect() };
        if let Some(chosen) = self.menu(&spec, &ids, out) {
            return chosen;
        }
        self.ask(out, |out| {
            let mut text = String::from("Select quality gates (enter numbers separated by spaces, then press Enter):\n");
            for (index, (id, label)) in choices.iter().enumerate() {
                text.push_str(&format!("> {} {}) {label}\n", if preselected.contains(id) { "[x]" } else { "[ ]" }, index + 1));
            }
            text.push_str(&format!("Toggle quality gates with space-separated numbers [1-{}]{}", ids.len(), if preselected.is_empty() { ": " } else { ", or press Enter to accept: " }));
            emit(out, &text);
            let line = self.console.read_line().ok_or_else(|| Stop::Fail(format!("Input ended before the gate selection. {NO_GATES}")))?;
            nonempty(toggle(&ids, preselected, &line, "quality-gate")?, "Select at least one quality gate.")
        })
    }

    pub fn architecture(&self, default: &str, out: &mut dyn Write) -> Result<String, String> {
        self.ask(out, |out| {
            let mut text = String::from("Select an architecture style:\n");
            ARCHITECTURE_LABELS.iter().enumerate().for_each(|(index, label)| text.push_str(&format!("> {}) {label}\n", index + 1)));
            text.push_str(&format!("Choose an architecture [1-{}, Enter={default}]: ", ARCHITECTURES.len()));
            emit(out, &text);
            let answer = self.read_or_default("architecture").unwrap_or_default();
            if answer.trim().is_empty() {
                return Ok(default.to_owned());
            }
            let choice: usize = answer.trim().parse().map_err(|_| Invalid(format!("Invalid architecture selection '{answer}'.")))?;
            ARCHITECTURES.get(choice.wrapping_sub(1)).map(|id| (*id).to_owned()).ok_or_else(|| Invalid(format!("Invalid architecture selection. Choose a number from 1 to {}.", ARCHITECTURES.len())).into())
        })
    }

    /// The projects to configure, from `ids` labelled `labels`, all ticked at first.
    pub fn projects(&self, labels: &[String], ids: &[String], out: &mut dyn Write) -> Result<Vec<String>, String> {
        let spec = MenuSpec { title: "Select the projects to configure", labels: labels.to_vec(), empty_selection: "Select at least one project.", initial: (0..ids.len()).collect() };
        if let Some(chosen) = self.menu(&spec, ids, out) {
            return chosen;
        }
        self.ask(out, |out| {
            let mut text = String::from("Select the projects to configure:\n");
            labels.iter().enumerate().for_each(|(index, label)| text.push_str(&format!("> [x] {}) {label}\n", index + 1)));
            text.push_str(&format!("Toggle projects with space-separated numbers [1-{}], or press Enter to accept: ", labels.len()));
            emit(out, &text);
            let line = self.console.read_line().ok_or_else(|| Stop::Fail(PROJECT_INPUT_ENDED.to_owned()))?;
            nonempty(toggle(ids, ids, &line, "project")?, "Select at least one project.")
        })
    }

    pub fn confirm(&self, question: &str, subject: &str, out: &mut dyn Write) -> bool {
        emit(out, question);
        self.read_or_default(subject).is_some_and(|answer| answer.trim().eq_ignore_ascii_case("y"))
    }

    /// The review before any file is written: Enter or y goes on.
    pub fn review(&self, out: &mut dyn Write) -> Result<bool, String> {
        self.ask(out, |out| {
            emit(out, "Proceed? [Y/n]: ");
            let Some(answer) = self.read_or_default("review") else { return Ok(false) };
            match answer.trim().to_lowercase().as_str() {
                "" | "y" | "yes" => Ok(true),
                "n" | "no" => Ok(false),
                _ => Err(Invalid("Answer y or n.".to_owned()).into()),
            }
        })
    }

    fn read_or_default(&self, question: &str) -> Option<String> {
        let answer = self.console.read_line();
        if answer.is_none() {
            log::info!("event=init-optional-default question={question} reason=end-of-input");
        }
        answer
    }
}

fn nonempty(selected: Vec<String>, message: &str) -> Result<Vec<String>, Stop> {
    if selected.is_empty() {
        return Err(Invalid(message.to_owned()).into());
    }
    Ok(selected)
}

/// `initial` with each numbered choice of `line` toggled.
fn toggle(ids: &[String], initial: &[String], line: &str, label: &str) -> Result<Vec<String>, Invalid> {
    let mut selected: Vec<String> = initial.iter().filter(|id| ids.contains(id)).cloned().collect();
    for token in line.trim().split([' ', ',']).filter(|token| !token.is_empty()) {
        let invalid = || Invalid(format!("Invalid {label} selection '{token}'. Choose numbers from 1 to {}.", ids.len()));
        let choice: usize = token.parse().map_err(|_| invalid())?;
        let id = ids.get(choice.wrapping_sub(1)).ok_or_else(invalid)?;
        match selected.iter().position(|known| known == id) {
            Some(index) => {
                selected.remove(index);
            }
            None => selected.push(id.clone()),
        }
    }
    Ok(selected)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggling_flips_each_number_and_rejects_the_rest() {
        let ids: Vec<String> = ["a", "b", "c"].map(str::to_owned).to_vec();
        assert_eq!(toggle(&ids, &ids[..1], "1 2, 3", "gate").map_err(|invalid| invalid.0).expect("valid"), ["b", "c"]);
        assert_eq!(toggle(&ids, &[], "4", "gate").err().map(|invalid| invalid.0).as_deref(), Some("Invalid gate selection '4'. Choose numbers from 1 to 3."));
        assert!(toggle(&ids, &[], "x", "gate").is_err());
    }
}
