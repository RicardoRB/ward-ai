//! Subtests of `node:test`, which a loop awaits one by one on purpose. They are told by the import
//! of the test function and the parameter its callback takes, never by a name.

use crate::domain::project::imports::imported_names;
use crate::domain::syntax::{leaf_text, leaves};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;

const TEST_PACKAGE: &str = "node:test";

/// The names of a file that run the tests of `node:test`.
pub(super) struct Subtests {
    runners: BTreeSet<String>,
}

fn words(node: &SyntaxNode) -> Vec<&str> {
    leaves(node).into_iter().map(leaf_text).collect()
}

impl Subtests {
    pub(super) fn of(root: &SyntaxNode) -> Self {
        let mut subtests = Self { runners: BTreeSet::new() };
        for import in imported_names(root) {
            subtests.bind(&import.specifier, &import.member, &import.local);
        }
        subtests.required(root);
        subtests
    }

    fn bind(&mut self, specifier: &str, member: &str, local: &str) {
        if specifier == TEST_PACKAGE && matches!(member, "default" | "*" | "test" | "it") {
            self.runners.insert(local.to_owned());
        }
    }

    /// `const test = require('node:test')` and `const { test: run } = require(..)`.
    fn required(&mut self, node: &SyntaxNode) {
        if node.kind == "variableDeclaration" {
            self.require(&words(node));
        }
        node.children.iter().for_each(|child| self.required(child));
    }

    fn require(&mut self, written: &[&str]) {
        let Some(at) = written.windows(2).position(|pair| pair == ["require", "("]) else {
            return;
        };
        let Some(specifier) = written.get(at + 2).map(|quoted| quoted.trim_matches(['"', '\''])) else {
            return;
        };
        match &written[..at.saturating_sub(1)] {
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

    /// Whether `node` is `await t.test(..)` of a test context `t`.
    pub(super) fn awaits(node: &SyntaxNode, contexts: &[String]) -> bool {
        let [word, value] = node.children.as_slice() else {
            return false;
        };
        word.kind == "'await'"
            && matches!(words(value).as_slice(), [context, ".", "test", "(", ..] if contexts.iter().any(|known| known == context))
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
