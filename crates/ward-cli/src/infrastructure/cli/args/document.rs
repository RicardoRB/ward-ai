//! `ward sbom` and `ward licenses`: their options and arguments.

use super::scan::{Opt, Scanner, HELP, VERBOSE, VERSION, flag, many, one, split, Convert};
use super::{Action, Topic};
use std::path::PathBuf;

/// The arguments of `ward sbom` and `ward licenses`; the scopes are checked when the command runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentArgs {
    pub directory: Option<PathBuf>,
    pub output: Option<PathBuf>,
    pub scopes: Vec<String>,
    /// `--name` of `ward sbom`.
    pub name: Option<String>,
}

static SBOM_OPTIONS: [Opt; 7] = [
    flag(HELP, Some('h')),
    flag(VERSION, Some('V')),
    flag(VERBOSE, None),
    one("--directory", Some('C'), "<dir>", Convert::Text),
    one("--output", Some('o'), "<file>", Convert::Text),
    many("--scopes", "<scope>"),
    one("--name", None, "<name>", Convert::Text),
];

/// `ward licenses` has no `--name`; Picocli rejects it as an unknown option.
pub(super) fn document_action(rest: &[String], base: usize, topic: Topic) -> Action {
    let sbom = topic == Topic::Sbom;
    let options: Vec<&Opt> = SBOM_OPTIONS.iter().filter(|option| sbom || option.long != "--name").collect();
    match Scanner::new(options, rest, base, false).scan() {
        Err(message) => Action::Error { message, topic },
        Ok(found) if found.has(HELP) => Action::Help(topic),
        Ok(found) if found.has(VERSION) => Action::Version,
        Ok(found) => {
            let args = DocumentArgs {
                directory: found.last("--directory").map(PathBuf::from),
                output: found.last("--output").map(PathBuf::from),
                scopes: split(&found.all("--scopes")),
                name: found.last("--name").map(str::to_owned),
            };
            if sbom { Action::Sbom(args) } else { Action::Licenses(args) }
        }
    }
}
