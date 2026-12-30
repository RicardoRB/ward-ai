//! The awaits in a loop that are on purpose: a pause written out, and a subtest of `node:test`.
//! Each is told by what the file declares or imports, never by what a function is called.

use crate::domain::project::imports::imported_names;
use crate::domain::syntax::{leaf_text, leaves};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::SyntaxNode;

const TIMER_PACKAGES: [&str; 2] = ["timers/promises", "node:timers/promises"];
const TEST_PACKAGE: &str = "node:test";

/// The names of a file that pause and the names that run its tests.
pub(super) struct Pauses {
    /// Functions whose call is a pause.
    sleepers: BTreeSet<String>,
    /// The test functions of `node:test`.
    runners: BTreeSet<String>,
    /// Whether the file declares a `setTimeout` of its own.
    own_timer: bool,
}

fn words(node: &SyntaxNode) -> Vec<&str> {
    leaves(node).into_iter().map(leaf_text).collect()
}

impl Pauses {
    pub(super) fn of(root: &SyntaxNode) -> Self {
        let mut pauses = Self { sleepers: BTreeSet::new(), runners: BTreeSet::new(), own_timer: false };
        for import in imported_names(root) {
            pauses.bind(&import.specifier, &import.member, &import.local);
        }
        let mut declared = BTreeMap::new();
        pauses.declarations(root, &mut declared);
        pauses.own_timer = declared.contains_key("setTimeout") && !pauses.sleepers.contains("setTimeout");
        let returning: Vec<String> = declared
            .into_iter()
            .filter(|(_, returned)| returned.as_ref().is_some_and(|value| pauses.is_pause(value)))
            .map(|(name, _)| name)
            .collect();
        pauses.sleepers.extend(returning);
        pauses
    }

    fn bind(&mut self, specifier: &str, member: &str, local: &str) {
        if TIMER_PACKAGES.contains(&specifier) && member == "setTimeout" {
            self.sleepers.insert(local.to_owned());
        }
        if specifier == TEST_PACKAGE && matches!(member, "default" | "*" | "test" | "it") {
            self.runners.insert(local.to_owned());
        }
    }

    /// Reads the `require`s of the file, and for each name it declares once the value it only
    /// returns, none when it does more or is declared twice.
    fn declarations<'t>(&mut self, node: &'t SyntaxNode, declared: &mut BTreeMap<String, Option<Vec<&'t str>>>) {
        if matches!(node.kind.as_str(), "functionDeclaration" | "variableDeclaration") {
            self.required(node);
            if let Some(name) = declared_name(node) {
                let returned = returned(node);
                declared.entry(name).and_modify(|value| *value = None).or_insert(returned);
            }
        }
        node.children.iter().for_each(|child| self.declarations(child, declared));
    }

    /// `const test = require('node:test')` and `const { setTimeout: sleep } = require(..)`.
    fn required(&mut self, declaration: &SyntaxNode) {
        let written = words(declaration);
        let Some(at) = written.windows(2).position(|pair| pair == ["require", "("]) else {
            return;
        };
        let Some(specifier) = written.get(at + 2).map(|quoted| quoted.trim_matches(['"', '\''])) else {
            return;
        };
        let pattern = &written[..at.saturating_sub(1)];
        match pattern {
            [name] => self.bind(specifier, "default", name),
            ["{", names @ .., "}"] => {
                for named in names.split(|word| *word == ",") {
                    if let (Some(member), Some(local)) = (named.first(), named.last()) {
                        self.bind(specifier, member, local);
                    }
                }
            }
            _ => {}
        }
    }

    /// Whether the written expression only waits: a call of a pause function, or a promise that a
    /// timer alone resolves.
    fn is_pause(&self, written: &[&str]) -> bool {
        match written {
            [name, "(", ..] => self.sleepers.contains(*name) && closes_at_end(&written[1..]),
            ["new", "Promise", rest @ ..] => !self.own_timer && resolved_by_timer(rest),
            _ => false,
        }
    }

    /// Whether `node` is `await` of a pause.
    pub(super) fn awaits_pause(&self, node: &SyntaxNode) -> bool {
        awaited(node).is_some_and(|value| self.is_pause(&words(value)))
    }

    /// Whether `node` is `await t.test(..)` of a test context `t`.
    pub(super) fn awaits_subtest(&self, node: &SyntaxNode, contexts: &[String]) -> bool {
        awaited(node).is_some_and(|value| {
            matches!(words(value).as_slice(), [context, ".", "test", "(", ..] if contexts.iter().any(|known| known == context))
        })
    }

    /// The name of the test context that `function` takes when `call` passes it to a test.
    pub(super) fn context_of(&self, call: &SyntaxNode, function: &SyntaxNode, contexts: &[String]) -> Option<String> {
        let callee = words(call.children.first()?);
        let runs = match callee.as_slice() {
            [runner] | [runner, ".", "test" | "skip" | "only" | "todo"] => {
                self.runners.contains(*runner) || contexts.iter().any(|known| known == runner)
            }
            _ => false,
        };
        let written = words(function);
        let parameter = written.iter().find(|word| !matches!(**word, "async" | "function" | "("))?;
        let name = parameter.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '$'));
        (runs && name).then(|| (*parameter).to_owned())
    }
}

/// The operand of `await`.
fn awaited(node: &SyntaxNode) -> Option<&SyntaxNode> {
    match node.children.as_slice() {
        [word, value] if word.kind == "'await'" => Some(value),
        _ => None,
    }
}

fn declared_name(declaration: &SyntaxNode) -> Option<String> {
    let name = declaration
        .children
        .iter()
        .find(|part| matches!(part.kind.as_str(), "identifier" | "identifierOrKeyWord" | "Identifier" | "assignable"))?;
    match words(name).as_slice() {
        [only] => Some((*only).to_owned()),
        _ => None,
    }
}

/// The expression that a function gives back and does nothing else.
fn returned(declaration: &SyntaxNode) -> Option<Vec<&str>> {
    let written = words(declaration);
    let arrow = written.iter().position(|word| *word == "=>");
    let body = match arrow {
        Some(at) => &written[at + 1..],
        None => {
            let open = written.iter().position(|word| *word == "{")?;
            &written[open..]
        }
    };
    match body {
        ["{", "return", value @ .., "}"] => Some(value.strip_suffix(&[";"]).unwrap_or(value).to_vec()),
        ["{", ..] => None,
        value if arrow.is_some() => Some(value.to_vec()),
        _ => None,
    }
}

/// Whether the parenthesis that opens `written` closes it.
fn closes_at_end(written: &[&str]) -> bool {
    matching(written) == Some(written.len() - 1)
}

/// Where the parenthesis that opens `written` closes.
fn matching(written: &[&str]) -> Option<usize> {
    let mut depth = 0_usize;
    written.iter().position(|word| {
        match *word {
            "(" => depth += 1,
            ")" => depth = depth.saturating_sub(1),
            _ => {}
        }
        depth == 0
    })
}

/// Whether `rest`, what follows `new Promise`, is `(resolve => setTimeout(resolve, ..))`.
fn resolved_by_timer(rest: &[&str]) -> bool {
    let Some(open) = rest.iter().position(|word| *word == "(") else {
        return false;
    };
    let arguments = &rest[open..];
    if !closes_at_end(arguments) {
        return false;
    }
    let executor = &arguments[1..arguments.len() - 1];
    let Some(resolve) = executor.iter().find(|word| !matches!(**word, "async" | "function" | "(")) else {
        return false;
    };
    let Some(at) = executor.windows(2).position(|pair| pair == ["setTimeout", "("]) else {
        return false;
    };
    let before = &executor[..at];
    let alone = matches!(before.last(), Some(&"=>")) || matches!(before, [.., "=>" | ")", "{"]);
    let call = &executor[at + 1..];
    let Some(close) = matching(call) else {
        return false;
    };
    let ends = call[close + 1..].iter().all(|word| matches!(*word, ";" | "}"));
    let first = &call[1..close];
    let resolves = first.first() == Some(resolve) && first.get(1).is_none_or(|next| *next == ",")
        || matches!(first, ["(", ")", "=>", name, "(", ..] if name == resolve);
    alone && ends && resolves
}
