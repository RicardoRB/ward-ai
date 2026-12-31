//! Reads of a stream reader in a loop, each of which takes the chunk after the one before. A
//! reader is told by what binds its name, never by the name: every binding of it in the file is
//! the value of a `getReader()` call.

use crate::domain::syntax::{leaf_text, leaves};
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// Where the names of a file are bound, and the loops of the file.
#[derive(Default)]
pub(super) struct Readers {
    /// The places each name takes a reader; none when something else binds it too.
    named: BTreeMap<String, Option<Vec<Span>>>,
    loops: Vec<Span>,
}

fn words(node: &SyntaxNode) -> Vec<&str> {
    leaves(node).into_iter().map(leaf_text).collect()
}

fn gets_reader(value: &SyntaxNode) -> bool {
    matches!(words(value).as_slice(), [.., ".", "getReader", "(", ")"])
}

fn holds(outer: Span, inner: Span) -> bool {
    outer.start_offset() <= inner.start_offset() && inner.end_offset() <= outer.end_offset()
}

impl Readers {
    pub(super) fn of(root: &SyntaxNode) -> Self {
        let mut readers = Self::default();
        readers.walk(root);
        readers
    }

    fn walk(&mut self, node: &SyntaxNode) {
        match node.kind.as_str() {
            "variableDeclaration" => self.declaration(node),
            "singleExpression" => self.assignment(node),
            "iterationStatement" => self.iteration(node),
            "bindingPattern" | "parameter" | "formalParameterArg" | "lastFormalParameterArg"
            | "arrowFunctionParameters" | "importStatement" => self.other(node),
            "catchProduction" | "functionDeclaration" | "classDeclaration" => self.identifiers(node),
            _ => {}
        }
        node.children.iter().for_each(|child| self.walk(child));
    }

    /// Every name written in `node` is bound to something that is no reader.
    fn other(&mut self, node: &SyntaxNode) {
        for word in words(node) {
            self.named.insert(word.to_owned(), None);
        }
    }

    fn identifiers(&mut self, node: &SyntaxNode) {
        // JavaScript writes a `catch` name as an assignable, TypeScript as an identifier
        let names = node.children.iter().filter(|child| matches!(child.kind.as_str(), "identifier" | "assignable"));
        names.for_each(|name| self.other(name));
    }

    fn bind(&mut self, name: &str, at: Span) {
        if let Some(places) = self.named.entry(name.to_owned()).or_insert_with(|| Some(Vec::new())) {
            places.push(at);
        }
    }

    /// `name = value` of a declaration; a declaration without a value binds nothing yet.
    fn declaration(&mut self, node: &SyntaxNode) {
        match node.children.as_slice() {
            [name, .., value] if words(name).len() == 1 && gets_reader(value) => {
                self.bind(&words(name).concat(), node.span);
            }
            [name] if words(name).len() == 1 => {}
            [name, ..] => self.other(name),
            [] => {}
        }
    }

    fn assignment(&mut self, node: &SyntaxNode) {
        let [target, operator, value] = node.children.as_slice() else {
            return;
        };
        let operator = words(operator).concat();
        if !operator.ends_with('=') || matches!(operator.as_str(), "==" | "===" | "!=" | "!==" | "<=" | ">=") {
            return;
        }
        match words(target).as_slice() {
            [name] if gets_reader(value) => self.bind(name, node.span),
            _ => self.other(target),
        }
    }

    /// A loop, whose head binds its variable to each value that is iterated.
    fn iteration(&mut self, node: &SyntaxNode) {
        self.loops.push(node.span);
        let head = node.children.iter().position(|child| matches!(child.kind.as_str(), "'of'" | "'in'"));
        if let Some(word) = head {
            node.children[..word].iter().for_each(|part| self.other(part));
        }
    }

    /// Whether `node` is `await reader.read(..)` with a reader made outside the loop nearest to it,
    /// so that each iteration reads the same stream again.
    pub(super) fn awaits_read(&self, node: &SyntaxNode) -> bool {
        let [_, value] = node.children.as_slice() else {
            return false;
        };
        let nearest = self.loops.iter().filter(|span| holds(**span, node.span)).max_by_key(|span| span.start_offset());
        let places = match words(value).as_slice() {
            [reader, ".", "read", "(", ..] => self.named.get(*reader),
            _ => None,
        };
        let (Some(nearest), Some(Some(places))) = (nearest, places) else {
            return false;
        };
        !places.is_empty() && !places.iter().any(|place| holds(*nearest, *place))
    }
}
