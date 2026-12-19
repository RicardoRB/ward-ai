//! `ward hook`: the `claude-code` and `native` subcommands, their options and arguments.

use super::scan::{Opt, Scanner, VERBOSE, flag, one, Convert};
use super::{Action, Topic};
use std::path::PathBuf;

/// The arguments of `ward hook claude-code` (`agent` is `None`) and `ward hook native`.
#[derive(Debug, PartialEq, Eq)]
pub struct HookArgs {
    pub directory: Option<PathBuf>,
    pub agent: Option<String>,
    pub event_stdin: bool,
    pub learn_after: i32,
}

static HOOK_CLAUDE_OPTIONS: [Opt; 4] = [
    flag(VERBOSE, None),
    flag("--event-stdin", None),
    one("--directory", Some('C'), "<dir>", Convert::Text),
    one("--learn-after", None, "<threshold>", Convert::LearnAfter),
];

static HOOK_NATIVE_OPTIONS: [Opt; 4] = [
    flag(VERBOSE, None),
    flag("--event-stdin", None),
    one("--directory", Some('C'), "<dir>", Convert::Text),
    one("--agent", None, "<agent>", Convert::Text),
];

/// The `--learn-after` of `ward hook claude-code` without the option.
const DEFAULT_LEARN_AFTER: i32 = 3;

pub(super) fn hook_action(rest: &[String], base: usize) -> Action {
    let words: Vec<(usize, &String)> = rest.iter().enumerate().filter(|(_, word)| word.as_str() != VERBOSE).collect();
    let Some(&(at, word)) = words.first() else { return Action::Silent(2) };
    let tail = &rest[at + 1..];
    match word.as_str() {
        "claude-code" => hook_subcommand(tail, base + at + 1, false),
        "native" => hook_subcommand(tail, base + at + 1, true),
        other if other.starts_with('-') => Action::Error { message: format!("Unknown option: '{other}'"), topic: Topic::Hook },
        other => Action::Error { message: format!("Unmatched argument at index {}: '{other}'", base + at), topic: Topic::Hook },
    }
}

fn hook_subcommand(rest: &[String], base: usize, native: bool) -> Action {
    let (options, topic): (&[Opt], Topic) = if native { (&HOOK_NATIVE_OPTIONS, Topic::HookNative) } else { (&HOOK_CLAUDE_OPTIONS, Topic::HookClaudeCode) };
    let found = match Scanner::new(options.iter().collect(), rest, base, false).scan() {
        Err(message) => return Action::Error { message, topic },
        Ok(found) => found,
    };
    let agent = found.last("--agent").map(str::to_owned);
    if native && agent.is_none() {
        return Action::Error { message: "Missing required option: '--agent=<agent>'".to_owned(), topic };
    }
    Action::Hook(HookArgs {
        directory: found.last("--directory").map(PathBuf::from),
        agent,
        event_stdin: found.has("--event-stdin"),
        learn_after: found.last("--learn-after").and_then(|value| value.parse().ok()).unwrap_or(DEFAULT_LEARN_AFTER),
    })
}
