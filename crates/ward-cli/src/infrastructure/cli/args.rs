//! Command line parsing with the rules of Picocli, which the 0.12.x CLI uses: long options as
//! `--name value` or `--name=value`, short options as `-C dir`, `-Cdir` or `-hV`, repeatable and
//! comma-separated options, and the same messages for a wrong command line. Not copied: Picocli's
//! "Did you mean" suggestions.

use crate::domain::finding::SeverityThreshold;
use crate::domain::init::AgentFiles;
use std::path::PathBuf;

/// The commands of the 0.12.x CLI, in the order of its help.
pub const COMMANDS: [&str; 13] = [
    "detect",
    "init",
    "check",
    "integrate",
    "hook",
    "doctor",
    "hotspots",
    "format",
    "loop",
    "rules",
    "vulnerabilities",
    "sbom",
    "licenses",
];

/// The command whose help a message or a request shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Topic {
    Root,
    Init,
    Check,
    Format,
    Detect,
    Doctor,
    Hotspots,
    Sbom,
    Licenses,
    Loop,
    Vulnerabilities,
    VulnerabilitiesUpdate,
    Rules,
    RulesList,
    RulesShow,
    RulesEnable,
    RulesDisable,
    Integrate,
    Hook,
    HookClaudeCode,
    HookNative,
}

/// The arguments of `ward hotspots`; the period and the format are checked when it runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotspotsArgs {
    pub directory: Option<PathBuf>,
    pub since: Option<String>,
    pub top: Option<i32>,
    pub format: String,
}

/// The arguments of `ward sbom` and `ward licenses`; the scopes are checked when the command runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentArgs {
    pub directory: Option<PathBuf>,
    pub output: Option<PathBuf>,
    pub scopes: Vec<String>,
    /// `--name` of `ward sbom`.
    pub name: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Text,
    Json,
    Sarif,
}

/// The arguments of `ward format`; the output format is checked when the command runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormatArgs {
    pub directory: Option<PathBuf>,
    pub check: bool,
    pub format: String,
    pub paths: Vec<PathBuf>,
}

/// `--scope`: which findings the `ward` gate keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScopeFilter {
    All,
    Production,
}

fn parse_scope(value: &str) -> Option<ScopeFilter> {
    match value.to_lowercase().as_str() {
        "all" => Some(ScopeFilter::All),
        "production" => Some(ScopeFilter::Production),
        _ => None,
    }
}

/// What `ward check` adds to what it reports.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ReportDetail {
    /// `--show-low-confidence`: list the findings of low confidence in the text report.
    pub low_confidence: bool,
    /// `--timings`: the time per phase, rule and file on stderr at the end.
    pub timings: bool,
}

/// The options of `ward check`, converted and checked one by one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckArgs {
    pub directory: Option<PathBuf>,
    pub format: Format,
    pub severity: SeverityThreshold,
    /// `--scope production` keeps the findings in production code only.
    pub scope: ScopeFilter,
    pub profiles: Vec<String>,
    pub gates: Vec<String>,
    pub paths: Vec<PathBuf>,
    pub fail_fast: bool,
    /// Threads wanted; 0 is `auto`. The runner is serial, so this changes nothing yet.
    pub jobs: usize,
    pub learn_after: Option<i32>,
    pub offline: bool,
    pub output: Option<PathBuf>,
    pub max_findings: Option<i32>,
    /// `--rule`: list only the findings of these rule ids.
    pub rules: Vec<String>,
    pub detail: ReportDetail,
    /// `--trace-file`: where to write the trace of the run.
    pub trace_file: Option<PathBuf>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    Help(Topic),
    Version,
    /// No command was given: the usage goes to stderr.
    Usage(Topic),
    Error { message: String, topic: Topic },
    Check(CheckArgs),
    Format(FormatArgs),
    Detect(Option<PathBuf>),
    Doctor(Option<PathBuf>),
    Hotspots(HotspotsArgs),
    Init(InitArgs),
    Sbom(DocumentArgs),
    Licenses(DocumentArgs),
    Loop(LoopArgs),
    Rules(RulesArgs),
    /// `ward vulnerabilities update`, with its `--directory`.
    VulnerabilitiesUpdate(Option<PathBuf>),
    Integrate(IntegrateArgs),
    Hook(HookArgs),
    /// Nothing is printed and the run exits with the code, as 0.12.x does for `ward hook` alone.
    Silent(i32),
    Other(String),
}

/// What `ward init` is allowed to do without asking.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Approval {
    pub yes: bool,
    /// Whether a declared tool may move to the version the toolchain needs without asking.
    pub accept_compatibility_updates: bool,
    /// Whether a Turborepo member's script that runs another command is replaced without asking.
    pub replace_scripts: bool,
}

/// Whether `ward init` installs or removes the quality hooks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HookSwitches {
    pub install: bool,
    pub remove: bool,
}

/// The arguments of `ward init`;
/// `--install-tool` changes nothing for the projects it supports, so it is accepted and dropped.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct InitArgs {
    pub directory: Option<PathBuf>,
    pub preset: Option<String>,
    pub gates: Vec<String>,
    pub integrations: Vec<String>,
    pub architecture: Option<String>,
    pub dry_run: bool,
    pub overwrite: bool,
    pub approval: Approval,
    /// The Xcode scheme of an Xcode project, instead of the one shared scheme.
    pub scheme: Option<String>,
    /// The CI provider whose workflow init writes.
    pub ci: Option<String>,
    pub agent_files: AgentFiles,
    pub hooks: HookSwitches,
    /// The tracked folder of shared quality hooks; `.githooks` when the option has no value.
    pub shared_hooks: Option<String>,
    /// The `--project` directories, relative to the start directory.
    pub projects: Vec<String>,
}

/// The arguments of `ward integrate`.
#[derive(Debug, PartialEq, Eq)]
pub struct IntegrateArgs {
    pub directory: Option<PathBuf>,
    pub agent: Option<String>,
    pub remove: bool,
    pub prompt_hook: bool,
}

/// The arguments of `ward hook claude-code` (`agent` is `None`) and `ward hook native`.
#[derive(Debug, PartialEq, Eq)]
pub struct HookArgs {
    pub directory: Option<PathBuf>,
    pub agent: Option<String>,
    pub event_stdin: bool,
    pub learn_after: i32,
}

/// A `ward rules` subcommand with its options.
#[derive(Debug, PartialEq, Eq)]
pub enum RulesArgs {
    List { directory: Option<PathBuf>, preset: Option<String>, language: Option<String>, category: Option<String>, selected: bool, format: String },
    Show { id: String, format: String },
    Enable { directory: Option<PathBuf>, ids: Vec<String> },
    Disable { directory: Option<PathBuf>, ids: Vec<String> },
}

/// The defaults of `ward loop`.
const DEFAULT_ITERATIONS: i32 = 3;
const DEFAULT_TIMEOUT_SECONDS: i32 = 300;

#[derive(Debug, PartialEq, Eq)]
pub struct LoopArgs {
    pub directory: Option<PathBuf>,
    pub task: String,
    pub agent_command: String,
    pub max_iterations: i32,
    pub timeout_seconds: i32,
    pub allow_dirty: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Parsed {
    pub verbose: bool,
    pub action: Action,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Arity {
    Flag,
    /// A flag that may take a value: inline, or the next argument when it is not an option.
    Optional,
    One,
    Many,
}

#[derive(Clone, Copy)]
enum Convert {
    Text,
    Format,
    Severity,
    Scope,
    Jobs,
    MaxFindings,
    LearnAfter,
    Int,
}

struct Opt {
    long: &'static str,
    short: Option<char>,
    arity: Arity,
    label: &'static str,
    convert: Convert,
}

const fn flag(long: &'static str, short: Option<char>) -> Opt {
    Opt { long, short, arity: Arity::Flag, label: "", convert: Convert::Text }
}

const fn one(long: &'static str, short: Option<char>, label: &'static str, convert: Convert) -> Opt {
    Opt { long, short, arity: Arity::One, label, convert }
}

const fn optional(long: &'static str, label: &'static str) -> Opt {
    Opt { long, short: None, arity: Arity::Optional, label, convert: Convert::Text }
}

const fn many(long: &'static str, label: &'static str) -> Opt {
    Opt { long, short: None, arity: Arity::Many, label, convert: Convert::Text }
}

const HELP: &str = "--help";
const VERSION: &str = "--version";
const VERBOSE: &str = "--verbose";

static ROOT_OPTIONS: [Opt; 3] = [flag(HELP, Some('h')), flag(VERSION, Some('V')), flag(VERBOSE, None)];

static CHECK_OPTIONS: [Opt; 19] = [
    flag(HELP, Some('h')),
    flag(VERSION, Some('V')),
    flag(VERBOSE, None),
    flag("--fail-fast", None),
    flag("--offline", None),
    flag("--timings", None),
    flag("--show-low-confidence", None),
    one("--directory", Some('C'), "<dir>", Convert::Text),
    one("--format", None, "<format>", Convert::Format),
    one("--severity", None, "<severity>", Convert::Severity),
    one("--scope", None, "<scope>", Convert::Scope),
    one("--jobs", None, "<n>", Convert::Jobs),
    one("--learn-after", None, "<n>", Convert::LearnAfter),
    one("--max-findings", None, "<n>", Convert::MaxFindings),
    one("--output", None, "<path>", Convert::Text),
    one("--trace-file", None, "<path>", Convert::Text),
    many("--gate", "<name>"),
    many("--path", "<path>"),
    many("--rule", "<id>"),
];

static PROFILE: Opt = many("--profile", "<profiles>");

static DETECT_OPTIONS: [Opt; 4] = [
    flag(HELP, Some('h')),
    flag(VERSION, Some('V')),
    flag(VERBOSE, None),
    one("--directory", Some('C'), "<dir>", Convert::Text),
];

static HOTSPOTS_OPTIONS: [Opt; 6] = [
    flag(HELP, Some('h')),
    flag(VERSION, Some('V')),
    flag(VERBOSE, None),
    one("--directory", Some('C'), "<dir>", Convert::Text),
    one("--since", None, "<period>", Convert::Text),
    one("--top", None, "<n>", Convert::Int),
];

static HOTSPOTS_FORMAT: Opt = one("--format", None, "<format>", Convert::Text);

static SBOM_OPTIONS: [Opt; 7] = [
    flag(HELP, Some('h')),
    flag(VERSION, Some('V')),
    flag(VERBOSE, None),
    one("--directory", Some('C'), "<dir>", Convert::Text),
    one("--output", Some('o'), "<file>", Convert::Text),
    many("--scopes", "<scope>"),
    one("--name", None, "<name>", Convert::Text),
];

static LOOP_OPTIONS: [Opt; 8] = [
    flag(HELP, Some('h')),
    flag(VERSION, Some('V')),
    flag(VERBOSE, None),
    flag("--allow-dirty", None),
    one("--agent-command", None, "<agentCommand>", Convert::Text),
    one("--directory", Some('C'), "<dir>", Convert::Text),
    one("--max-iterations", None, "<maxIterations>", Convert::Int),
    one("--timeout-seconds", None, "<timeoutSeconds>", Convert::Int),
];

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

static INTEGRATE_OPTIONS: [Opt; 6] = [
    flag(HELP, Some('h')),
    flag(VERSION, Some('V')),
    flag(VERBOSE, None),
    flag("--prompt-hook", None),
    flag("--remove", None),
    one("--directory", Some('C'), "<dir>", Convert::Text),
];

static INIT_OPTIONS: [Opt; 22] = [
    flag(HELP, Some('h')),
    flag(VERSION, Some('V')),
    flag(VERBOSE, None),
    flag("--accept-compatibility-updates", None),
    flag("--agent-rules", None),
    flag("--dry-run", None),
    flag("--overwrite", None),
    flag("--prompt-hook", None),
    flag("--quality-hooks", None),
    flag("--remove-quality-hooks", None),
    flag("--replace-scripts", None),
    flag("--yes", None),
    optional("--shared-hooks", "<dir>"),
    one("--architecture", None, "<architecture>", Convert::Text),
    one("--directory", Some('C'), "<dir>", Convert::Text),
    one("--ci", None, "<ci>", Convert::Text),
    one("--preset", None, "<preset>", Convert::Text),
    one("--scheme", None, "<name>", Convert::Text),
    many("--gate", "<gates>"),
    many("--install-tool", "<installTools>"),
    many("--integration", "<integrations>"),
    many("--project", "<dir>"),
];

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

static FORMAT_OPTIONS: [Opt; 6] = [
    flag(HELP, Some('h')),
    flag(VERSION, Some('V')),
    flag(VERBOSE, None),
    flag("--check", None),
    one("--directory", Some('C'), "<dir>", Convert::Text),
    one("--format", None, "<format>", Convert::Text),
];

/// What a scan of one command's arguments found.
#[derive(Default)]
struct Found {
    flags: Vec<&'static str>,
    values: Vec<(&'static str, String)>,
    positionals: Vec<String>,
    /// The index in the argument list of each positional, for the unmatched-argument message.
    positional_at: Vec<usize>,
}

impl Found {
    fn has(&self, flag: &str) -> bool {
        self.flags.contains(&flag)
    }

    fn all(&self, long: &str) -> Vec<&str> {
        self.values.iter().filter(|(name, _)| *name == long).map(|(_, value)| value.as_str()).collect()
    }

    fn last(&self, long: &str) -> Option<&str> {
        self.all(long).last().copied()
    }
}

struct Scanner<'a> {
    options: Vec<&'a Opt>,
    args: &'a [String],
    base: usize,
    at: usize,
    plain_only: bool,
    allow_positionals: bool,
    found: Found,
}

impl<'a> Scanner<'a> {
    fn new(options: Vec<&'a Opt>, args: &'a [String], base: usize, allow_positionals: bool) -> Self {
        Scanner { options, args, base, at: 0, plain_only: false, allow_positionals, found: Found::default() }
    }

    fn scan(mut self) -> Result<Found, String> {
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
fn convert(option: &Opt, typed: &str, value: &str) -> Result<(), String> {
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

fn parse_format(value: &str) -> Option<Format> {
    match value.to_lowercase().as_str() {
        "text" => Some(Format::Text),
        "json" => Some(Format::Json),
        "sarif" => Some(Format::Sarif),
        _ => None,
    }
}

fn number(value: &str) -> Result<i32, String> {
    value.parse::<i32>().map_err(|_| format!("java.lang.NumberFormatException: For input string: \"{value}\""))
}

fn parse_jobs(value: &str) -> Result<usize, String> {
    if value.eq_ignore_ascii_case("auto") {
        return Ok(0);
    }
    usize::try_from(number(value)?)
        .ok()
        .filter(|jobs| *jobs >= 1)
        .ok_or_else(|| "java.lang.IllegalArgumentException: expected a number of at least 1, or auto".to_owned())
}

fn parse_max_findings(value: &str) -> Result<i32, String> {
    if value.eq_ignore_ascii_case("all") {
        return Ok(0);
    }
    let max = number(value)?;
    (max >= 0)
        .then_some(max)
        .ok_or_else(|| "java.lang.IllegalArgumentException: expected 0 (no limit) or a positive number".to_owned())
}

/// Parses the process arguments. `jobs_default` is `$WARD_JOBS`, converted like `--jobs`.
pub fn parse(args: &[String], jobs_default: Option<&str>) -> Parsed {
    let root = match scan_root(args) {
        Ok(root) => root,
        Err(message) => return Parsed { verbose: false, action: Action::Error { message, topic: Topic::Root } },
    };
    let action = root_action(args, &root, jobs_default);
    Parsed { verbose: args.iter().any(|arg| arg == VERBOSE), action }
}

struct Root {
    help: bool,
    version: bool,
    command: Option<usize>,
}

fn scan_root(args: &[String]) -> Result<Root, String> {
    let mut root = Root { help: false, version: false, command: None };
    for (at, arg) in args.iter().enumerate() {
        if !arg.starts_with('-') || arg == "-" {
            root.command = Some(at);
            break;
        }
        let found = Scanner::new(ROOT_OPTIONS.iter().collect(), std::slice::from_ref(arg), at, false).scan();
        let found = found.map_err(|_| format!("Unknown option: '{arg}'"))?;
        root.help |= found.has(HELP);
        root.version |= found.has(VERSION);
    }
    Ok(root)
}

fn root_action(args: &[String], root: &Root, jobs_default: Option<&str>) -> Action {
    let Some(at) = root.command else {
        return if root.help {
            Action::Help(Topic::Root)
        } else if root.version {
            Action::Version
        } else {
            Action::Usage(Topic::Root)
        };
    };
    if root.help {
        return Action::Help(Topic::Root);
    }
    let name = args[at].as_str();
    if !COMMANDS.contains(&name) {
        return Action::Error { message: format!("Unmatched argument at index {at}: '{name}'"), topic: Topic::Root };
    }
    if root.version {
        return Action::Version;
    }
    command_action(name, &args[at + 1..], at + 1, jobs_default)
}

fn command_action(name: &str, rest: &[String], base: usize, jobs_default: Option<&str>) -> Action {
    match name {
        "check" => check_action(rest, base, jobs_default),
        "format" => format_action(rest, base),
        "detect" => detect_action(rest, base),
        "doctor" => doctor_action(rest, base),
        "hotspots" => hotspots_action(rest, base),
        "init" => init_action(rest, base),
        "sbom" => document_action(rest, base, Topic::Sbom),
        "licenses" => document_action(rest, base, Topic::Licenses),
        "loop" => loop_action(rest, base),
        "vulnerabilities" => vulnerabilities_action(rest, base),
        "rules" => rules_action(rest, base),
        "integrate" => integrate_action(rest, base),
        "hook" => hook_action(rest, base),
        other => Action::Other(other.to_owned()),
    }
}

fn integrate_action(rest: &[String], base: usize) -> Action {
    let topic = Topic::Integrate;
    match Scanner::new(INTEGRATE_OPTIONS.iter().collect(), rest, base, true).scan() {
        Err(message) => Action::Error { message, topic },
        Ok(found) if found.has(HELP) => Action::Help(topic),
        // 0.12.x declares no version for the command, so `-V` prints nothing.
        Ok(found) if found.has(VERSION) => Action::Silent(0),
        Ok(found) if found.positionals.len() > 1 => Action::Error { message: format!("Unmatched argument at index {}: '{}'", found.positional_at[1], found.positionals[1]), topic },
        Ok(found) => Action::Integrate(IntegrateArgs {
            directory: found.last("--directory").map(PathBuf::from),
            agent: found.positionals.first().cloned(),
            remove: found.has("--remove"),
            prompt_hook: found.has("--prompt-hook"),
        }),
    }
}

fn hook_action(rest: &[String], base: usize) -> Action {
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

fn detect_action(rest: &[String], base: usize) -> Action {
    match Scanner::new(DETECT_OPTIONS.iter().collect(), rest, base, false).scan() {
        Err(message) => Action::Error { message, topic: Topic::Detect },
        Ok(found) if found.has(HELP) => Action::Help(Topic::Detect),
        Ok(found) if found.has(VERSION) => Action::Version,
        Ok(found) => Action::Detect(found.last("--directory").map(PathBuf::from)),
    }
}

fn hotspots_action(rest: &[String], base: usize) -> Action {
    let options: Vec<&Opt> = HOTSPOTS_OPTIONS.iter().chain(std::iter::once(&HOTSPOTS_FORMAT)).collect();
    match Scanner::new(options, rest, base, false).scan() {
        Err(message) => Action::Error { message, topic: Topic::Hotspots },
        Ok(found) if found.has(HELP) => Action::Help(Topic::Hotspots),
        Ok(found) if found.has(VERSION) => Action::Version,
        Ok(found) => Action::Hotspots(HotspotsArgs {
            directory: found.last("--directory").map(PathBuf::from),
            since: found.last("--since").map(str::to_owned),
            top: found.last("--top").and_then(|value| value.parse().ok()),
            format: found.last("--format").unwrap_or("text").to_owned(),
        }),
    }
}

fn doctor_action(rest: &[String], base: usize) -> Action {
    match Scanner::new(DETECT_OPTIONS.iter().collect(), rest, base, false).scan() {
        Err(message) => Action::Error { message, topic: Topic::Doctor },
        Ok(found) if found.has(HELP) => Action::Help(Topic::Doctor),
        // 0.12.x declares no version for the command, so `-V` prints nothing.
        Ok(found) if found.has(VERSION) => Action::Silent(0),
        Ok(found) => Action::Doctor(found.last("--directory").map(PathBuf::from)),
    }
}

fn init_action(rest: &[String], base: usize) -> Action {
    let topic = Topic::Init;
    match Scanner::new(INIT_OPTIONS.iter().collect(), rest, base, false).scan() {
        Err(message) => Action::Error { message, topic },
        Ok(found) if found.has(HELP) => Action::Help(topic),
        // 0.12.x declares no version for the command, so `-V` prints nothing.
        Ok(found) if found.has(VERSION) => Action::Silent(0),
        Ok(found) => Action::Init(InitArgs {
            directory: found.last("--directory").map(PathBuf::from),
            preset: found.last("--preset").map(str::to_owned),
            gates: split(&found.all("--gate")),
            integrations: split(&found.all("--integration")),
            architecture: found.last("--architecture").map(str::to_owned),
            ci: found.last("--ci").map(str::to_owned),
            agent_files: AgentFiles { rules: found.has("--agent-rules"), prompt_hook: found.has("--prompt-hook") },
            hooks: HookSwitches { install: found.has("--quality-hooks"), remove: found.has("--remove-quality-hooks") },
            shared_hooks: found.has("--shared-hooks").then(|| found.last("--shared-hooks").unwrap_or(".githooks").to_owned()),
            dry_run: found.has("--dry-run"),
            overwrite: found.has("--overwrite"),
            approval: Approval { yes: found.has("--yes"), accept_compatibility_updates: found.has("--accept-compatibility-updates"), replace_scripts: found.has("--replace-scripts") },
            scheme: found.last("--scheme").map(str::to_owned),
            projects: found.all("--project").into_iter().map(str::to_owned).collect(),
        }),
    }
}

/// `ward licenses` has no `--name`; Picocli rejects it as an unknown option.
fn document_action(rest: &[String], base: usize, topic: Topic) -> Action {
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

fn loop_action(rest: &[String], base: usize) -> Action {
    let error = |message: String| Action::Error { message, topic: Topic::Loop };
    match Scanner::new(LOOP_OPTIONS.iter().collect(), rest, base, true).scan() {
        Err(message) => error(message),
        Ok(found) if found.has(HELP) => Action::Help(Topic::Loop),
        Ok(found) if found.has(VERSION) => Action::Version,
        Ok(found) => match loop_args(&found) {
            Ok(args) => Action::Loop(args),
            Err(message) => error(message),
        },
    }
}

fn loop_args(found: &Found) -> Result<LoopArgs, String> {
    let Some(task) = found.positionals.first() else {
        return Err("Missing required parameter: '<task>'".to_owned());
    };
    if let Some(at) = found.positional_at.get(1) {
        return Err(format!("Unmatched argument at index {at}: '{}'", found.positionals[1]));
    }
    let agent_command = found.last("--agent-command").ok_or("Missing required option: '--agent-command=<agentCommand>'")?;
    let number = |name: &str, default: i32| found.last(name).and_then(|value| value.parse().ok()).unwrap_or(default);
    Ok(LoopArgs {
        directory: found.last("--directory").map(PathBuf::from),
        task: task.clone(),
        agent_command: agent_command.to_owned(),
        max_iterations: number("--max-iterations", DEFAULT_ITERATIONS),
        timeout_seconds: number("--timeout-seconds", DEFAULT_TIMEOUT_SECONDS),
        allow_dirty: found.has("--allow-dirty"),
    })
}

fn vulnerabilities_action(rest: &[String], base: usize) -> Action {
    let words: Vec<(usize, &String)> = rest.iter().enumerate().filter(|(_, word)| word.as_str() != VERBOSE).collect();
    let Some(&(at, name)) = words.first() else {
        return Action::Usage(Topic::Vulnerabilities);
    };
    match name.as_str() {
        "update" => vulnerabilities_update(&rest[at + 1..], base + at + 1),
        other if other.starts_with('-') => Action::Error { message: format!("Unknown option: '{other}'"), topic: Topic::Vulnerabilities },
        other => Action::Error { message: format!("Unmatched argument at index {}: '{other}'", base + at), topic: Topic::Vulnerabilities },
    }
}

fn vulnerabilities_update(rest: &[String], base: usize) -> Action {
    match Scanner::new(DETECT_OPTIONS.iter().collect(), rest, base, false).scan() {
        Err(message) => Action::Error { message, topic: Topic::VulnerabilitiesUpdate },
        Ok(found) if found.has(HELP) => Action::Help(Topic::VulnerabilitiesUpdate),
        Ok(found) if found.has(VERSION) => Action::Version,
        Ok(found) => Action::VulnerabilitiesUpdate(found.last("--directory").map(PathBuf::from)),
    }
}

fn rules_action(rest: &[String], base: usize) -> Action {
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

fn format_action(rest: &[String], base: usize) -> Action {
    match Scanner::new(FORMAT_OPTIONS.iter().collect(), rest, base, true).scan() {
        Err(message) => Action::Error { message, topic: Topic::Format },
        Ok(found) if found.has(HELP) => Action::Help(Topic::Format),
        Ok(found) if found.has(VERSION) => Action::Version,
        Ok(found) => Action::Format(FormatArgs {
            directory: found.last("--directory").map(PathBuf::from),
            check: found.has("--check"),
            format: found.last("--format").unwrap_or("text").to_owned(),
            paths: found.positionals.iter().map(PathBuf::from).collect(),
        }),
    }
}

fn check_action(rest: &[String], base: usize, jobs_default: Option<&str>) -> Action {
    let options: Vec<&Opt> = CHECK_OPTIONS.iter().chain(std::iter::once(&PROFILE)).collect();
    match Scanner::new(options, rest, base, false).scan() {
        Err(message) => Action::Error { message, topic: Topic::Check },
        Ok(found) if found.has(HELP) => Action::Help(Topic::Check),
        Ok(found) if found.has(VERSION) => Action::Version,
        Ok(found) => match check_args(&found, jobs_default) {
            Ok(args) => Action::Check(args),
            Err(message) => Action::Error { message, topic: Topic::Check },
        },
    }
}

fn split(values: &[&str]) -> Vec<String> {
    values.iter().flat_map(|value| value.split(',')).map(str::to_owned).collect()
}

fn check_args(found: &Found, jobs_default: Option<&str>) -> Result<CheckArgs, String> {
    let jobs_text = found.last("--jobs").or(jobs_default).unwrap_or("auto");
    let jobs = parse_jobs(jobs_text)
        .map_err(|cause| format!("Invalid value for option '--jobs': cannot convert '{jobs_text}' to int ({cause})"))?;
    Ok(CheckArgs {
        directory: found.last("--directory").map(PathBuf::from),
        format: found.last("--format").and_then(parse_format).unwrap_or(Format::Text),
        severity: found.last("--severity").and_then(|v| SeverityThreshold::parse(v).ok()).unwrap_or(SeverityThreshold::Warning),
        scope: found.last("--scope").and_then(parse_scope).unwrap_or(ScopeFilter::All),
        profiles: split(&found.all("--profile")),
        gates: split(&found.all("--gate")),
        paths: found.all("--path").into_iter().map(PathBuf::from).collect(),
        fail_fast: found.has("--fail-fast"),
        jobs,
        learn_after: found.last("--learn-after").and_then(|v| v.parse().ok()),
        offline: found.has("--offline"),
        output: found.last("--output").map(PathBuf::from),
        max_findings: found.last("--max-findings").and_then(|v| parse_max_findings(v).ok()),
        rules: split(&found.all("--rule")),
        detail: ReportDetail { low_confidence: found.has("--show-low-confidence"), timings: found.has("--timings") },
        trace_file: found.last("--trace-file").map(PathBuf::from),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn max_findings_all_is_zero_and_rule_may_repeat_or_list_ids() {
        assert_eq!(check("check --max-findings all").max_findings, Some(0));
        assert_eq!(check("check --rule a --rule b,c").rules, ["a", "b", "c"]);
    }

    #[test]
    fn scope_production_is_read_and_anything_else_is_rejected() {
        assert_eq!(check("check").scope, ScopeFilter::All);
        assert_eq!(check("check --scope production").scope, ScopeFilter::Production);
        assert_eq!(check("check --scope=ALL").scope, ScopeFilter::All);
        assert_eq!(
            message("check --scope loud"),
            "Invalid value for option '--scope': cannot convert 'loud' to Scope (java.lang.IllegalArgumentException: expected all or production)"
        );
    }

    #[test]
    fn the_document_commands_read_directory_output_scopes_and_the_sbom_name() {
        let Action::Sbom(sbom) = action("sbom -C /p -o out.json --scopes runtime,test --scopes provided --name app") else { panic!("an sbom action") };
        assert_eq!(sbom.directory, Some(PathBuf::from("/p")));
        assert_eq!((sbom.output, sbom.name), (Some(PathBuf::from("out.json")), Some("app".to_owned())));
        assert_eq!(sbom.scopes, ["runtime", "test", "provided"]);
        let Action::Licenses(licenses) = action("licenses --output=n.txt") else { panic!("a licenses action") };
        assert_eq!((licenses.output, licenses.name, licenses.scopes), (Some(PathBuf::from("n.txt")), None, Vec::new()));
        assert!(matches!(action("licenses --name x"), Action::Error { topic: Topic::Licenses, .. }));
        assert!(matches!(action("sbom --nope"), Action::Error { topic: Topic::Sbom, .. }));
        assert_eq!(action("sbom -V"), Action::Version);
    }

    fn words(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_owned).collect()
    }

    fn action(line: &str) -> Action {
        parse(&words(line), None).action
    }

    fn message(line: &str) -> String {
        match action(line) {
            Action::Error { message, .. } => message,
            other => panic!("not an error: {other:?}"),
        }
    }

    fn check(line: &str) -> CheckArgs {
        match action(line) {
            Action::Check(args) => args,
            other => panic!("not a check: {other:?}"),
        }
    }

    #[test]
    fn the_root_takes_help_version_verbose_and_a_command() {
        assert_eq!(action(""), Action::Usage(Topic::Root));
        assert_eq!(action("-h"), Action::Help(Topic::Root));
        assert_eq!(action("--help check"), Action::Help(Topic::Root));
        assert_eq!(action("-V"), Action::Version);
        assert_eq!(action("-hV"), Action::Help(Topic::Root));
        assert_eq!(action("--version check"), Action::Version);
        assert!(parse(&words("--verbose check"), None).verbose);
        assert!(parse(&words("check --verbose"), None).verbose);
        assert!(!parse(&words("check"), None).verbose);
        assert_eq!(action("init --gate mypy,pytest --integration none -C app --ci github --yes"), Action::Init(InitArgs { directory: Some(PathBuf::from("app")), gates: vec!["mypy".into(), "pytest".into()], integrations: vec!["none".into()], approval: Approval { yes: true, ..Approval::default() }, ci: Some("github".into()), ..InitArgs::default() }));
        assert_eq!(action("init -V"), Action::Silent(0));
        assert_eq!(action("doctor -C app"), Action::Doctor(Some(PathBuf::from("app"))));
        assert_eq!(action("doctor -V"), Action::Silent(0));
        assert_eq!(action("hotspots"), Action::Hotspots(HotspotsArgs { directory: None, since: None, top: None, format: "text".to_owned() }));
        assert_eq!(
            action("hotspots -C d --since 6m --top 3 --format json"),
            Action::Hotspots(HotspotsArgs { directory: Some(PathBuf::from("d")), since: Some("6m".to_owned()), top: Some(3), format: "json".to_owned() })
        );
        assert_eq!(action("hotspots --help"), Action::Help(Topic::Hotspots));
        assert!(matches!(action("hotspots --top x"), Action::Error { topic: Topic::Hotspots, .. }));
        assert_eq!(action("detect"), Action::Detect(None));
        assert_eq!(action("vulnerabilities"), Action::Usage(Topic::Vulnerabilities));
        assert_eq!(action("vulnerabilities --verbose"), Action::Usage(Topic::Vulnerabilities));
        assert_eq!(action("vulnerabilities update"), Action::VulnerabilitiesUpdate(None));
        assert_eq!(action("vulnerabilities --verbose update -C d"), Action::VulnerabilitiesUpdate(Some(PathBuf::from("d"))));
        assert_eq!(action("vulnerabilities update -h"), Action::Help(Topic::VulnerabilitiesUpdate));
        assert_eq!(action("vulnerabilities update -V"), Action::Version);
        assert!(matches!(action("vulnerabilities update --nope"), Action::Error { topic: Topic::VulnerabilitiesUpdate, .. }));
        assert_eq!(message("vulnerabilities bogus"), "Unmatched argument at index 1: 'bogus'");
        assert_eq!(message("vulnerabilities --bogus"), "Unknown option: '--bogus'");
        assert_eq!(
            action("loop x --agent-command a -C d --max-iterations 2 --allow-dirty"),
            Action::Loop(LoopArgs {
                directory: Some(PathBuf::from("d")),
                task: "x".to_owned(),
                agent_command: "a".to_owned(),
                max_iterations: 2,
                timeout_seconds: 300,
                allow_dirty: true
            })
        );
        let message = |line: &str| match action(line) {
            Action::Error { message, topic: Topic::Loop } => message,
            other => panic!("{other:?}"),
        };
        assert_eq!(message("loop"), "Missing required parameter: '<task>'");
        assert_eq!(message("loop x"), "Missing required option: '--agent-command=<agentCommand>'");
        assert_eq!(message("loop x y --agent-command a"), "Unmatched argument at index 2: 'y'");
        assert_eq!(message("loop x --agent-command a --max-iterations q"), "Invalid value for option '--max-iterations': 'q' is not an int");
        assert_eq!(action("loop --help"), Action::Help(Topic::Loop));
        assert_eq!(action("loop -V"), Action::Version);
        assert_eq!(action("detect -C app"), Action::Detect(Some(PathBuf::from("app"))));
        assert_eq!(action("detect --help"), Action::Help(Topic::Detect));
        assert_eq!(action("detect -V"), Action::Version);
        assert!(matches!(action("detect --nope"), Action::Error { topic: Topic::Detect, .. }));
    }

    #[test]
    fn root_mistakes_name_the_argument() {
        assert_eq!(message("bogus"), "Unmatched argument at index 0: 'bogus'");
        assert_eq!(message("--verbose bogus"), "Unmatched argument at index 1: 'bogus'");
        assert_eq!(message("--nope"), "Unknown option: '--nope'");
        assert_eq!(message("-x"), "Unknown option: '-x'");
    }

    #[test]
    fn long_options_take_a_value_after_a_space_or_an_equals_sign() {
        let args = check("check --format=json --severity error --output=r.json");
        assert_eq!((args.format, args.severity), (Format::Json, SeverityThreshold::Error));
        assert_eq!(args.output, Some(PathBuf::from("r.json")));
    }

    #[test]
    fn the_directory_has_three_short_forms() {
        for line in ["check -C d", "check -Cd", "check -C=d", "check --directory d", "check --directory=d"] {
            assert_eq!(check(line).directory, Some(PathBuf::from("d")), "{line}");
        }
    }

    #[test]
    fn repeatable_options_collect_and_split_on_commas() {
        let args = check("check --gate a,b --gate c --profile x,y --profile z --path p --path q");
        assert_eq!(args.gates, ["a", "b", "c"]);
        assert_eq!(args.profiles, ["x", "y", "z"]);
        assert_eq!(args.paths, [PathBuf::from("p"), PathBuf::from("q")]);
    }

    #[test]
    fn flags_and_numbers_are_read_with_their_defaults() {
        let args = check("check --fail-fast --offline --learn-after 3 --max-findings 0 --jobs auto");
        assert!(args.fail_fast && args.offline);
        assert_eq!((args.learn_after, args.max_findings, args.jobs), (Some(3), Some(0), 0));
        let plain = check("check");
        assert_eq!((plain.format, plain.severity, plain.jobs), (Format::Text, SeverityThreshold::Warning, 0), "auto by default");
        assert_eq!(parse(&words("check"), Some("4")).action, Action::Check(CheckArgs { jobs: 4, ..plain.clone() }));
        let timed = check("check --timings --trace-file run.json");
        assert_eq!((timed.detail.timings, timed.trace_file), (true, Some(PathBuf::from("run.json"))));
        assert_eq!((plain.detail.timings, plain.trace_file), (false, None));
    }

    #[test]
    fn a_wrong_value_gets_the_message_of_its_converter() {
        assert_eq!(
            message("check --format xml"),
            "Invalid value for option '--format': cannot convert 'xml' to Format (java.lang.IllegalArgumentException: expected text, json or sarif)"
        );
        assert_eq!(
            message("check --severity loud"),
            "Invalid value for option '--severity': cannot convert 'loud' to SeverityThreshold (java.lang.IllegalArgumentException: expected error, warning or info)"
        );
        assert_eq!(
            message("check --jobs 0"),
            "Invalid value for option '--jobs': cannot convert '0' to int (java.lang.IllegalArgumentException: expected a number of at least 1, or auto)"
        );
        assert_eq!(
            message("check --jobs abc"),
            "Invalid value for option '--jobs': cannot convert 'abc' to int (java.lang.NumberFormatException: For input string: \"abc\")"
        );
        assert_eq!(
            message("check --max-findings -1"),
            "Invalid value for option '--max-findings': cannot convert '-1' to Integer (java.lang.IllegalArgumentException: expected 0 (no limit) or a positive number)"
        );
        assert_eq!(
            message("check --max-findings x"),
            "Invalid value for option '--max-findings': cannot convert 'x' to Integer (java.lang.NumberFormatException: For input string: \"x\")"
        );
        assert_eq!(message("check --learn-after abc"), "Invalid value for option '--learn-after': 'abc' is not an int");
    }

    #[test]
    fn a_bad_jobs_environment_value_is_reported_like_the_option() {
        let parsed = parse(&words("check"), Some("many"));
        assert_eq!(
            parsed.action,
            Action::Error {
                message: "Invalid value for option '--jobs': cannot convert 'many' to int (java.lang.NumberFormatException: For input string: \"many\")".to_owned(),
                topic: Topic::Check
            }
        );
    }

    #[test]
    fn structural_mistakes_name_the_option_or_the_argument() {
        assert_eq!(message("check --format"), "Missing required parameter for option '--format' (<format>)");
        assert_eq!(message("check --gate --fail-fast"), "Missing required parameter for option '--gate' (<name>)");
        assert_eq!(message("check -C"), "Missing required parameter for option '-C' (<dir>)");
        assert_eq!(message("check --format=json --format=text"), "option '--format' (<format>) should be specified only once");
        assert_eq!(message("check --bogus"), "Unknown option: '--bogus'");
        assert_eq!(message("check -x"), "Unknown option: '-x'");
        assert_eq!(message("check --fail-fast=yes"), "Unknown option: '--fail-fast=yes'");
        assert_eq!(message("check extra"), "Unmatched argument at index 1: 'extra'");
        assert!(matches!(action("check --"), Action::Check(_)));
        assert_eq!(message("check -- --x"), "Unmatched argument at index 2: '--x'");
    }

    #[test]
    fn help_and_version_win_over_the_command_that_follows() {
        assert_eq!(action("check -h"), Action::Help(Topic::Check));
        assert_eq!(action("check --help --format json"), Action::Help(Topic::Check));
        assert_eq!(action("check -V"), Action::Version);
        assert_eq!(action("format -h"), Action::Help(Topic::Format));
        assert_eq!(action("sbom -h"), Action::Help(Topic::Sbom));
        assert_eq!(action("licenses --help"), Action::Help(Topic::Licenses));
        assert_eq!(action("format -V"), Action::Version);
    }

    #[test]
    fn format_takes_paths_and_its_own_options() {
        assert_eq!(
            action("format --check -C d --format json a.py src"),
            Action::Format(FormatArgs {
                directory: Some(PathBuf::from("d")),
                check: true,
                format: "json".to_owned(),
                paths: vec![PathBuf::from("a.py"), PathBuf::from("src")],
            })
        );
        assert_eq!(
            action("format -- -odd"),
            Action::Format(FormatArgs { directory: None, check: false, format: "text".to_owned(), paths: vec![PathBuf::from("-odd")] })
        );
        assert_eq!(message("format --bogus"), "Unknown option: '--bogus'");
    }
}
