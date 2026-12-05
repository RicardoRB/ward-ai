//! The names a pattern binds: a parameter, a `let`, a loop item, a match arm or an `if let`.
use super::walk::Walk;
use crate::domain::trees::{child, is_token, name};
use std::collections::{BTreeSet, HashSet};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::scope::{BindingFlag, BindingKind, ReferenceAccess};

const DESTRUCTURING: [&str; 4] = [
    "tuplePattern",
    "structPattern",
    "tupleStructPattern",
    "slicePattern",
];

/// How a pattern binds: the kind, whether binding writes the name, whether a `cfg` or `allow`
/// attribute gates it, and the names it bound so far.
struct Binder {
    kind: BindingKind,
    written: bool,
    gated: bool,
    seen: HashSet<String>,
}

fn has_token(node: &SyntaxNode, kind: &str) -> bool {
    node.children.iter().any(|c| is_token(c, kind))
}

impl Walk {
    /// A function or closure parameter: binds its pattern and walks its type.
    pub(super) fn parameter(&mut self, node: &SyntaxNode) {
        for part in &node.children {
            if part.kind == "pattern" || part.kind == "patternNoTopAlt" {
                self.bind(part, BindingKind::Parameter, false, false);
            } else {
                self.visit(part);
            }
        }
    }

    /// Declares the names `pattern` binds.
    pub(super) fn bind(&mut self, pattern: &SyntaxNode, kind: BindingKind, written: bool, gated: bool) {
        let mut binder = Binder {
            kind,
            written,
            gated,
            seen: HashSet::new(),
        };
        self.pattern_node(pattern, &mut binder, false);
    }

    fn pattern_node(&mut self, node: &SyntaxNode, binder: &mut Binder, nested: bool) {
        match node.kind.as_str() {
            "identifierPattern" => self.identifier_pattern(node, binder, nested),
            "structPatternField" => self.pattern_field(node, binder),
            "pathInExpression" | "macroInvocation" | "qualifiedPathInExpression" => self.visit(node),
            kind => {
                let inside = nested || DESTRUCTURING.contains(&kind);
                node.children
                    .iter()
                    .for_each(|c| self.pattern_node(c, binder, inside));
            }
        }
    }

    fn identifier_pattern(&mut self, node: &SyntaxNode, binder: &mut Binder, nested: bool) {
        let Some(identifier) = child(node, "identifier") else {
            return;
        };
        let mutable = has_token(node, "'mut'");
        let sub = child(node, "pattern");
        let text = name(identifier);
        let constant = sub.is_none()
            && !mutable
            && !has_token(node, "'ref'")
            && text.chars().next().is_some_and(char::is_uppercase);
        if constant {
            self.builder
                .reference(&text, identifier.span, ReferenceAccess::Read);
            return;
        }
        self.declare_bound(identifier, mutable, nested, binder);
        if let Some(sub) = sub {
            self.pattern_node(sub, binder, true);
        }
    }

    fn pattern_field(&mut self, node: &SyntaxNode, binder: &mut Binder) {
        if has_token(node, "':'") {
            if let Some(pattern) = child(node, "pattern") {
                self.pattern_node(pattern, binder, true);
            }
        } else if let Some(identifier) = child(node, "identifier") {
            self.declare_bound(identifier, has_token(node, "'mut'"), true, binder);
        }
    }

    fn declare_bound(&mut self, identifier: &SyntaxNode, mutable: bool, nested: bool, binder: &mut Binder) {
        let text = name(identifier);
        if !binder.seen.insert(text.clone()) {
            return;
        }
        let mut flags = BTreeSet::new();
        if nested {
            flags.insert(BindingFlag::Destructured);
        }
        if binder.gated {
            flags.insert(BindingFlag::Exported);
        }
        let kind = match binder.kind {
            BindingKind::Parameter => BindingKind::Parameter,
            _ if mutable => BindingKind::Variable,
            _ => BindingKind::Constant,
        };
        self.builder.declare(&text, kind, identifier.span, flags);
        if binder.written {
            self.builder
                .reference(&text, identifier.span, ReferenceAccess::Write);
        }
    }
}
