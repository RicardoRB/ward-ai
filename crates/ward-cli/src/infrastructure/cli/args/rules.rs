//! `ward rules`: its subcommands, options and arguments.

use super::scan::{Opt, Scanner, HELP, VERBOSE, VERSION, flag, one, Convert};
use super::{Action, Topic};
use std::path::PathBuf;

/// A `ward rules` subcommand with its options.
#[derive(Debug, PartialEq, Eq)]
pub enum RulesArgs {
    List { directory: Option<PathBuf>, preset: Option<String>, language: Option<String>, category: Option<String>, selected: bool, format: String },
    Show { id: String, format: String },
    Enable { directory: Option<PathBuf>, ids: Vec<String> },
    Disable { directory: Option<PathBuf>, ids: Vec<String> },
}

static RULES_LIST_OPTIONS: [Opt; 9] = [
    flag(HELP, Some('h')),
    flag(VERSION, Some('V')),
    flag(VERBOSE, None),
    flag("--selected", None),
    one("--directory", Some('C'), "<dir>", Convert::Text),
    one("--preset", None, "<preset>", Convert::Text),
    one("--language", None, "<language>", Convert::Text),
    one("--category", None, "<category>", Convert::Text),
    one("--format", None, "<format>", Convert::Text),
];

static RULES_SHOW_OPTIONS: [Opt; 4] = [flag(HELP, Some('h')), flag(VERSION, Some('V')), flag(VERBOSE, None), one("--format", None, "<format>", Convert::Text)];

static RULES_EDIT_OPTIONS: [Opt; 4] = [flag(HELP, Some('h')), flag(VERSION, Some('V')), flag(VERBOSE, None), one("--directory", Some('C'), "<dir>", Convert::Text)];

pub(super) fn rules_action(rest: &[String], base: usize) -> Action {
    let words: Vec<(usize, &String)> = rest.iter().enumerate().filter(|(_, word)| word.as_str() != VERBOSE).collect();
    let Some(&(at, name)) = words.first() else {
        return Action::Usage(Topic::Rules);
    };
    let tail = &rest[at + 1..];
    let after = base + at + 1;
    match name.as_str() {
        "list" => rules_list(tail, after),
        "show" => rules_show(tail, after),
        "enable" => rules_edit(tail, after, true),
        "disable" => rules_edit(tail, after, false),
        other if other.starts_with('-') => Action::Error { message: format!("Unknown option: '{other}'"), topic: Topic::Rules },
        other => Action::Error { message: format!("Unmatched argument at index {}: '{other}'", base + at), topic: Topic::Rules },
    }
}

fn rules_list(rest: &[String], base: usize) -> Action {
    match Scanner::new(RULES_LIST_OPTIONS.iter().collect(), rest, base, false).scan() {
        Err(message) => Action::Error { message, topic: Topic::RulesList },
        Ok(found) if found.has(HELP) => Action::Help(Topic::RulesList),
        Ok(found) if found.has(VERSION) => Action::Version,
        Ok(found) => Action::Rules(RulesArgs::List {
            directory: found.last("--directory").map(PathBuf::from),
            preset: found.last("--preset").map(str::to_owned),
            language: found.last("--language").map(str::to_owned),
            category: found.last("--category").map(str::to_owned),
            selected: found.has("--selected"),
            format: found.last("--format").unwrap_or("text").to_owned(),
        }),
    }
}

fn rules_show(rest: &[String], base: usize) -> Action {
    let error = |message: String| Action::Error { message, topic: Topic::RulesShow };
    match Scanner::new(RULES_SHOW_OPTIONS.iter().collect(), rest, base, true).scan() {
        Err(message) => error(message),
        Ok(found) if found.has(HELP) => Action::Help(Topic::RulesShow),
        Ok(found) if found.has(VERSION) => Action::Version,
        Ok(found) => match (found.positionals.first(), found.positional_at.get(1)) {
            (None, _) => error("Missing required parameter: '<id>'".to_owned()),
            (Some(_), Some(at)) => error(format!("Unmatched argument at index {at}: '{}'", found.positionals[1])),
            (Some(id), None) => Action::Rules(RulesArgs::Show { id: id.clone(), format: found.last("--format").unwrap_or("text").to_owned() }),
        },
    }
}

fn rules_edit(rest: &[String], base: usize, enable: bool) -> Action {
    let topic = if enable { Topic::RulesEnable } else { Topic::RulesDisable };
    match Scanner::new(RULES_EDIT_OPTIONS.iter().collect(), rest, base, true).scan() {
        Err(message) => Action::Error { message, topic },
        Ok(found) if found.has(HELP) => Action::Help(topic),
        Ok(found) if found.has(VERSION) => Action::Version,
        Ok(found) if found.positionals.is_empty() => Action::Error { message: "Missing required parameter: '<id>'".to_owned(), topic },
        Ok(found) => {
            let directory = found.last("--directory").map(PathBuf::from);
            let ids = found.positionals;
            Action::Rules(if enable { RulesArgs::Enable { directory, ids } } else { RulesArgs::Disable { directory, ids } })
        }
    }
}
