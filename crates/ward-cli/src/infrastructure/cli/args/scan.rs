//! The scanner every command shares: option descriptions, the scan of one command's arguments and
//! the converters of option values.

use super::Format;
use super::check::parse_scope;
use crate::domain::finding::SeverityThreshold;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Arity {
    Flag,
    /// A flag that may take a value: inline, or the next argument when it is not an option.
    Optional,
    One,
    Many,
}

#[derive(Clone, Copy)]
pub(super) enum Convert {
    Text,
    Format,
    Severity,
    Scope,
    Jobs,
    MaxFindings,
    LearnAfter,
    Int,
}

pub(super) struct Opt {
    pub(super) long: &'static str,
    pub(super) short: Option<char>,
    pub(super) arity: Arity,
    pub(super) label: &'static str,
    pub(super) convert: Convert,
}

pub(super) const fn flag(long: &'static str, short: Option<char>) -> Opt {
    Opt { long, short, arity: Arity::Flag, label: "", convert: Convert::Text }
}

pub(super) const fn one(long: &'static str, short: Option<char>, label: &'static str, convert: Convert) -> Opt {
    Opt { long, short, arity: Arity::One, label, convert }
}

pub(super) const fn optional(long: &'static str, label: &'static str) -> Opt {
    Opt { long, short: None, arity: Arity::Optional, label, convert: Convert::Text }
}

pub(super) const fn many(long: &'static str, label: &'static str) -> Opt {
    Opt { long, short: None, arity: Arity::Many, label, convert: Convert::Text }
}

pub(super) const HELP: &str = "--help";
pub(super) const VERSION: &str = "--version";
pub(super) const VERBOSE: &str = "--verbose";

pub(super) static ROOT_OPTIONS: [Opt; 3] = [flag(HELP, Some('h')), flag(VERSION, Some('V')), flag(VERBOSE, None)];

/// What a scan of one command's arguments found.
#[derive(Default)]
pub(super) struct Found {
    pub(super) flags: Vec<&'static str>,
    pub(super) values: Vec<(&'static str, String)>,
    pub(super) positionals: Vec<String>,
    /// The index in the argument list of each positional, for the unmatched-argument message.
    pub(super) positional_at: Vec<usize>,
}

impl Found {
    pub(super) fn has(&self, flag: &str) -> bool {
        self.flags.contains(&flag)
    }

    pub(super) fn all(&self, long: &str) -> Vec<&str> {
        self.values.iter().filter(|(name, _)| *name == long).map(|(_, value)| value.as_str()).collect()
    }

    pub(super) fn last(&self, long: &str) -> Option<&str> {
        self.all(long).last().copied()
    }
}

pub(super) struct Scanner<'a> {
    options: Vec<&'a Opt>,
    args: &'a [String],
    base: usize,
    at: usize,
    plain_only: bool,
    allow_positionals: bool,
    found: Found,
}

impl<'a> Scanner<'a> {
    pub(super) fn new(options: Vec<&'a Opt>, args: &'a [String], base: usize, allow_positionals: bool) -> Self {
        Scanner { options, args, base, at: 0, plain_only: false, allow_positionals, found: Found::default() }
    }

    pub(super) fn scan(mut self) -> Result<Found, String> {
        while self.at < self.args.len() {
            let arg = self.args[self.at].clone();
            self.at += 1;
            self.token(&arg)?;
        }
        Ok(self.found)
    }

    fn token(&mut self, arg: &str) -> Result<(), String> {
        if self.plain_only || !arg.starts_with('-') || arg == "-" {
            return self.positional(arg);
        }
        if arg == "--" {
            self.plain_only = true;
            return Ok(());
        }
        match arg.strip_prefix("--") {
            Some(long) => self.long(arg, long),
            None => self.short(arg),
        }
    }

    fn positional(&mut self, arg: &str) -> Result<(), String> {
        if self.allow_positionals {
            self.found.positionals.push(arg.to_owned());
            self.found.positional_at.push(self.base + self.at - 1);
            return Ok(());
        }
        Err(format!("Unmatched argument at index {}: '{}'", self.base + self.at - 1, arg))
    }

    fn long(&mut self, arg: &str, long: &str) -> Result<(), String> {
        let (name, inline) = match long.split_once('=') {
            Some((name, value)) => (name, Some(value.to_owned())),
            None => (long, None),
        };
        let option = self.options.iter().copied().find(|o| o.long.trim_start_matches('-') == name);
        let Some(option) = option.filter(|o| inline.is_none() || o.arity != Arity::Flag) else {
            return Err(format!("Unknown option: '{arg}'"));
        };
        self.apply(option, &format!("--{name}"), inline)
    }

    fn short(&mut self, arg: &str) -> Result<(), String> {
        let letters = &arg[1..];
        for (offset, letter) in letters.char_indices() {
            let Some(option) = self.options.iter().copied().find(|o| o.short == Some(letter)) else {
                return Err(format!("Unknown option: '{arg}'"));
            };
            if option.arity == Arity::Flag {
                self.apply(option, &format!("-{letter}"), None)?;
                continue;
            }
            let rest = &letters[offset + letter.len_utf8()..];
            let inline = (!rest.is_empty()).then(|| rest.strip_prefix('=').unwrap_or(rest).to_owned());
            return self.apply(option, &format!("-{letter}"), inline);
        }
        Ok(())
    }

    fn apply(&mut self, option: &'a Opt, typed: &str, inline: Option<String>) -> Result<(), String> {
        if option.arity == Arity::Flag {
            self.found.flags.push(option.long);
            return Ok(());
        }
        if option.arity == Arity::Optional {
            self.found.flags.push(option.long);
            let next = self.args.get(self.at).filter(|next| !next.starts_with('-')).cloned();
            if let Some(value) = inline.or_else(|| next.inspect(|_| self.at += 1)) {
                self.found.values.push((option.long, value));
            }
            return Ok(());
        }
        let value = match inline {
            Some(value) => value,
            None => self.next_value(option, typed)?,
        };
        convert(option, typed, &value)?;
        if option.arity == Arity::One && self.found.values.iter().any(|(name, _)| *name == option.long) {
            return Err(format!("option '{typed}' ({}) should be specified only once", option.label));
        }
        self.found.values.push((option.long, value));
        Ok(())
    }

    fn next_value(&mut self, option: &Opt, typed: &str) -> Result<String, String> {
        let missing = || format!("Missing required parameter for option '{typed}' ({})", option.label);
        let next = self.args.get(self.at).ok_or_else(missing)?;
        let looks_like_option = self.options.iter().any(|o| o.long == next.as_str() || o.short.is_some_and(|s| *next == format!("-{s}")));
        if looks_like_option {
            return Err(missing());
        }
        self.at += 1;
        Ok(next.clone())
    }
}

/// Checks a value the way its Java converter does, with the same message.
pub(super) fn convert(option: &Opt, typed: &str, value: &str) -> Result<(), String> {
    let invalid = |detail: String| format!("Invalid value for option '{typed}': {detail}");
    let cannot = |to: &str, cause: &str| invalid(format!("cannot convert '{value}' to {to} ({cause})"));
    match option.convert {
        Convert::Text => Ok(()),
        Convert::Format => parse_format(value).map(|_| ()).ok_or_else(|| cannot("Format", "java.lang.IllegalArgumentException: expected text, json or sarif")),
        Convert::Severity => SeverityThreshold::parse(value).map(|_| ()).map_err(|m| cannot("SeverityThreshold", &format!("java.lang.IllegalArgumentException: {m}"))),
        Convert::Scope => parse_scope(value).map(|_| ()).ok_or_else(|| cannot("Scope", "java.lang.IllegalArgumentException: expected all or production")),
        Convert::Jobs => parse_jobs(value).map(|_| ()).map_err(|cause| cannot("int", &cause)),
        Convert::MaxFindings => parse_max_findings(value).map(|_| ()).map_err(|cause| cannot("Integer", &cause)),
        Convert::Int | Convert::LearnAfter => value.parse::<i32>().map(|_| ()).map_err(|_| invalid(format!("'{value}' is not an int"))),
    }
}

pub(super) fn parse_format(value: &str) -> Option<Format> {
    match value.to_lowercase().as_str() {
        "text" => Some(Format::Text),
        "json" => Some(Format::Json),
        "sarif" => Some(Format::Sarif),
        _ => None,
    }
}

pub(super) fn number(value: &str) -> Result<i32, String> {
    value.parse::<i32>().map_err(|_| format!("java.lang.NumberFormatException: For input string: \"{value}\""))
}

pub(super) fn parse_jobs(value: &str) -> Result<usize, String> {
    if value.eq_ignore_ascii_case("auto") {
        return Ok(0);
    }
    usize::try_from(number(value)?)
        .ok()
        .filter(|jobs| *jobs >= 1)
        .ok_or_else(|| "java.lang.IllegalArgumentException: expected a number of at least 1, or auto".to_owned())
}

pub(super) fn parse_max_findings(value: &str) -> Result<i32, String> {
    if value.eq_ignore_ascii_case("all") {
        return Ok(0);
    }
    let max = number(value)?;
    (max >= 0)
        .then_some(max)
        .ok_or_else(|| "java.lang.IllegalArgumentException: expected 0 (no limit) or a positive number".to_owned())
}

pub(super) fn split(values: &[&str]) -> Vec<String> {
    values.iter().flat_map(|value| value.split(',')).map(str::to_owned).collect()
}
