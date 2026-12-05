//! Declares the names of binding patterns and records the names of assignment targets. A pattern
//! is an identifier, or an array or object literal of patterns; the grammars share these shapes.

use super::walk::Walk;
use crate::domain::syntax::{parts, text};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::scope::{BindingFlag, BindingKind, ReferenceAccess};

const WRAPPERS: [&str; 12] = [
    "assignable",
    "identifierOrPattern",
    "identifierName",
    "identifierOrKeyWord",
    "reservedWord",
    "keyword",
    "identifier",
    "singleExpression",
    "arrayElement",
    "expressionSequence",
    "bindingPattern",
    "moduleExportName",
];
/// Words that read like a name but are no reference, such as the `import` of `import()`.
const RESERVED: [&str; 6] = ["this", "super", "null", "true", "false", "import"];
const TYPE_NODES: [&str; 3] = ["typeAnnotation", "typeParameters", "typeArguments"];
const PROPERTY_ASSIGNMENT: &str = "propertyAssignment";
const TRIPLE: usize = 3;

/// Descends through the nodes that wrap one operand.
pub(super) fn unwrap(node: &SyntaxNode) -> &SyntaxNode {
    let mut current = node;
    loop {
        let inner = parts(current);
        if WRAPPERS.contains(&current.kind.as_str()) && inner.len() == 1 {
            current = inner[0];
        } else {
            return current;
        }
    }
}

/// Whether `node` is a single name token.
pub(super) fn is_name(node: &SyntaxNode) -> bool {
    let word = text(node);
    node.children.is_empty() && is_word(&word) && !RESERVED.contains(&word.as_str())
}

fn is_word(word: &str) -> bool {
    let mut chars = word.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_' || c == '$')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$')
}

/// The name token a node is made of alone.
pub(super) fn name_of(node: &SyntaxNode) -> Option<&SyntaxNode> {
    let inner = unwrap(node);
    is_name(inner).then_some(inner)
}

/// A shorthand property `{ id }`: a property whose only part is the name it binds.
pub(super) fn is_shorthand(node: &SyntaxNode) -> bool {
    node.kind == PROPERTY_ASSIGNMENT && parts(node).len() == 1
}

fn is_container(node: &SyntaxNode) -> bool {
    matches!(
        node.kind.as_str(),
        "arrayLiteral" | "objectLiteral" | "elementList" | "arrayElement"
    )
}

/// A shorthand property with a default, `{ id = value }`.
fn is_property_default(node: &SyntaxNode) -> bool {
    let inner = parts(node);
    node.kind == PROPERTY_ASSIGNMENT && inner.len() == TRIPLE && text(inner[1]) == "="
}

fn is_assignment_with_default(node: &SyntaxNode) -> bool {
    let inner = parts(node);
    node.kind == "singleExpression" && inner.len() == TRIPLE && text(inner[1]) == "="
}

fn has_token(node: &SyntaxNode, token: &str) -> bool {
    parts(node).iter().any(|part| text(part) == token)
}

fn is_keyed_property(node: &SyntaxNode) -> bool {
    node.kind == PROPERTY_ASSIGNMENT && has_token(node, ":")
}

impl Walk {
    /// Declares the names `pattern` binds in scope `scope`, each with a write; the defaults and
    /// computed keys inside the pattern are visited as expressions.
    pub(super) fn declare_pattern(
        &mut self,
        pattern: &SyntaxNode,
        scope: usize,
        kind: BindingKind,
        flags: &BTreeSet<BindingFlag>,
        destructured: bool,
    ) {
        let inner = unwrap(pattern);
        if TYPE_NODES.contains(&inner.kind.as_str()) {
            return;
        }
        if is_name(inner) {
            self.declare_name(inner, scope, kind, flags, destructured);
        } else if is_assignment_with_default(inner) {
            let found = parts(inner);
            self.declare_pattern(found[0], scope, kind, flags, destructured);
            self.visit(found[2]);
        } else {
            self.declare_parts(inner, scope, kind, flags, destructured);
        }
    }

    fn declare_parts(
        &mut self,
        inner: &SyntaxNode,
        scope: usize,
        kind: BindingKind,
        flags: &BTreeSet<BindingFlag>,
        destructured: bool,
    ) {
        let found = parts(inner);
        if is_keyed_property(inner) {
            self.visit(found[0]);
            self.declare_pattern(found[found.len() - 1], scope, kind, flags, true);
        } else if is_property_default(inner) {
            self.declare_pattern(found[0], scope, kind, flags, true);
            self.visit(found[2]);
        } else {
            let nested = destructured || is_container(inner);
            for part in found {
                self.declare_pattern(part, scope, kind, flags, nested);
            }
        }
    }

    fn declare_name(
        &mut self,
        name: &SyntaxNode,
        scope: usize,
        kind: BindingKind,
        flags: &BTreeSet<BindingFlag>,
        destructured: bool,
    ) {
        let mut all = flags.clone();
        if destructured {
            all.insert(BindingFlag::Destructured);
        }
        let word = text(name);
        self.builder.declare_in(scope, &word, kind, name.span, all);
        self.builder
            .reference_in(scope, &word, name.span, ReferenceAccess::Write);
    }

    /// Records the names an assignment target writes; `compound` also reads them.
    pub(super) fn target(&mut self, node: &SyntaxNode, compound: bool) {
        let inner = unwrap(node);
        if is_name(inner) {
            let word = text(inner);
            if compound {
                self.builder
                    .reference(&word, inner.span, ReferenceAccess::Read);
            }
            self.builder
                .reference(&word, inner.span, ReferenceAccess::Write);
        } else if is_container(inner) {
            for part in parts(inner) {
                self.target(part, compound);
            }
        } else if is_keyed_property(inner) {
            let found = parts(inner);
            self.visit(found[0]);
            self.target(found[found.len() - 1], compound);
        } else if is_shorthand(inner) {
            self.target(parts(inner)[0], compound);
        } else if is_property_default(inner) || is_assignment_with_default(inner) {
            let found = parts(inner);
            self.target(found[0], compound);
            self.visit(found[2]);
        } else if !inner.children.is_empty() {
            self.visit(inner);
        }
    }
}
