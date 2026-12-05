//! Which exception types a later `except` clause of the same `try` catches, from the classes the
//! file declares, the built-in hierarchy and the common standard-library exceptions (written from
//! the Python documentation). A type found in none of them is taken to derive from `Exception`
//! only, so a later handler hides a finding only when it is `Exception`, `BaseException`, a bare
//! `except`, or a type those tables prove to be a supertype.
use super::helpers::of_kinds;
use std::collections::{BTreeSet, HashMap, VecDeque};
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::spaced_text;

const BASE: &str = "BaseException";
const EXCEPTION: &str = "Exception";
const OS_ERROR: &str = "OSError";
const CONNECTION: &str = "ConnectionError";
const UNICODE: &str = "UnicodeError";

/// `(parent, children)`: every child derives from the parent.
const LINKS: &[(&str, &[&str])] = &[
    (BASE, &[EXCEPTION]),
    (BASE, &["KeyboardInterrupt", "SystemExit", "GeneratorExit"]),
    (
        "ArithmeticError",
        &["ZeroDivisionError", "OverflowError", "FloatingPointError"],
    ),
    ("LookupError", &["KeyError", "IndexError"]),
    ("ValueError", &[UNICODE]),
    (UNICODE, &["UnicodeDecodeError", "UnicodeEncodeError"]),
    ("RuntimeError", &["NotImplementedError", "RecursionError"]),
    ("ImportError", &["ModuleNotFoundError"]),
    ("NameError", &["UnboundLocalError"]),
    ("SyntaxError", &["IndentationError"]),
    ("IndentationError", &["TabError"]),
    (
        OS_ERROR,
        &[
            CONNECTION,
            "FileNotFoundError",
            "PermissionError",
            "FileExistsError",
            "IsADirectoryError",
            "NotADirectoryError",
            "TimeoutError",
            "BlockingIOError",
            "ChildProcessError",
            "InterruptedError",
            "ProcessLookupError",
        ],
    ),
    (
        CONNECTION,
        &[
            "BrokenPipeError",
            "ConnectionAbortedError",
            "ConnectionRefusedError",
            "ConnectionResetError",
        ],
    ),
    ("ArithmeticError", &["DecimalException"]),
    (
        "DecimalException",
        &[
            "Clamped",
            "Rounded",
            "Subnormal",
            "Inexact",
            "InvalidOperation",
        ],
    ),
    (
        "DecimalException",
        &["DivisionByZero", "FloatOperation", "Underflow", "Overflow"],
    ),
    ("ZeroDivisionError", &["DivisionByZero"]),
    ("TypeError", &["FloatOperation"]),
    ("Inexact", &["Underflow", "Overflow"]),
    ("Rounded", &["Underflow", "Overflow"]),
    ("Subnormal", &["Underflow"]),
    ("ValueError", &["JSONDecodeError"]),
    ("SubprocessError", &["CalledProcessError", "TimeoutExpired"]),
    (
        OS_ERROR,
        &[
            "herror",
            "gaierror",
            "SSLError",
            "URLError",
            "SameFileError",
        ],
    ),
    ("URLError", &["HTTPError", "ContentTooShortError"]),
    (BASE, &["CancelledError"]),
];

static PARENTS: LazyLock<HashMap<&'static str, Vec<&'static str>>> = LazyLock::new(|| {
    let mut parents: HashMap<&str, Vec<&str>> = HashMap::new();
    for (parent, children) in LINKS {
        for child in *children {
            parents.entry(child).or_default().push(parent);
        }
    }
    parents
});

fn canonical(type_: &str) -> &str {
    match type_ {
        "IOError" | "EnvironmentError" | "WindowsError" => OS_ERROR,
        other => other,
    }
}

fn simple(name: &str) -> &str {
    name.rsplit('.').next().unwrap_or(name)
}

/// The bases, by last name, of every class the tree declares.
fn local_classes(root: &SyntaxNode) -> HashMap<String, Vec<String>> {
    let mut classes = HashMap::new();
    for visit in of_kinds(root, &["classdef"]) {
        let text = spaced_text(visit.node);
        if let Some((name, bases)) = header(text.trim()) {
            classes.insert(name, bases);
        }
    }
    classes
}

/// The name and bases of `class Name(Base, Other):`.
fn header(text: &str) -> Option<(String, Vec<String>)> {
    let rest = text.strip_prefix("class")?;
    if !rest.starts_with(char::is_whitespace) {
        return None;
    }
    let rest = rest.trim_start();
    let end = rest.find(|c: char| !(c.is_alphanumeric() || c == '_'))?;
    let (name, after) = rest.split_at(end);
    if name.is_empty() {
        return None;
    }
    let after = after.trim_start();
    let bases = match after.strip_prefix('(') {
        Some(open) => open.split_once(')')?.0,
        None if after.starts_with(':') => "",
        None => return None,
    };
    let bases = bases
        .split(',')
        .map(str::trim)
        .filter(|base| !base.is_empty() && !base.contains('='))
        .map(|base| canonical(simple(base)).to_owned())
        .collect();
    Some((name.to_owned(), bases))
}

/// The exception types the file knows.
pub(super) struct Scope {
    local: HashMap<String, Vec<String>>,
}

impl Scope {
    /// The scope of the file `root`.
    pub(super) fn of(root: &SyntaxNode) -> Self {
        Self {
            local: local_classes(root),
        }
    }

    fn bases_of(&self, type_: &str) -> Vec<String> {
        self.local.get(type_).cloned().unwrap_or_else(|| {
            PARENTS
                .get(simple(type_))
                .map(|found| found.iter().map(|base| (*base).to_owned()).collect())
                .unwrap_or_else(|| vec![EXCEPTION.to_owned()])
        })
    }

    /// The type and every base it derives from, following all bases of each.
    fn ancestors(&self, type_: &str) -> BTreeSet<String> {
        let mut chain = BTreeSet::new();
        let mut pending = VecDeque::from([type_.to_owned()]);
        while let Some(next) = pending.pop_front() {
            let current = canonical(&next).to_owned();
            if chain.insert(current.clone()) && current != BASE {
                pending.extend(self.bases_of(&current));
            }
        }
        chain
    }

    /// Whether every type of `clause` is caught by one of the `later` clauses.
    pub(super) fn caught_by_later(&self, clause: &str, later: &[String]) -> bool {
        let thrown = names(clause);
        !thrown.is_empty()
            && thrown.iter().all(|type_| {
                later.iter().any(|clause| {
                    let caught = names(clause);
                    caught.is_empty() || {
                        let chain = self.ancestors(type_);
                        caught.iter().any(|name| chain.contains(name))
                    }
                })
            })
    }
}

/// The type names of a clause's text; empty for a bare `except`.
fn names(clause: &str) -> Vec<String> {
    let mut text = clause.trim();
    text = text.strip_prefix("except").unwrap_or(text);
    if let Some(at) = text.find(" as ") {
        text = &text[..at];
    }
    let compact: String = text
        .chars()
        .filter(|c| !matches!(c, '(' | ')' | '*') && !c.is_whitespace())
        .collect();
    compact
        .split(',')
        .filter(|name| !name.is_empty())
        .map(|name| canonical(simple(name)).to_owned())
        .collect()
}
