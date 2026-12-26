//! Walks a Kotlin syntax tree and records its scopes: members in class scopes, parameters in
//! function and lambda scopes, locals in block scopes. Types are not references. A class with
//! supertypes, an interface, an enum, an object literal, an extension function and a lambda with no
//! parameters are open, because they bring in names the file does not spell, and so is a class that
//! has a companion object.

use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::scope::{
    BindingFlag, BindingKind, ReferenceAccess, ScopeBuilder, ScopeKind, UnitScopes,
};
use ward_analysis_engine::domain::check::{leaf_text, text as dotted};

/// The kinds whose subtrees hold no names that the scopes read.
const SKIPPED: [&str; 11] = [
    "type",
    "userType",
    "typeParameters",
    "typeArguments",
    "typeConstraints",
    "annotations",
    "annotation",
    "modifierList",
    "receiverType",
    "labelDefinition",
    "typeTest",
];

/// The walk over one tree, with the scopes it has recorded so far.
pub(super) struct Walk {
    pub(super) builder: ScopeBuilder,
    /// The scope the next reads are made from, when it is not the current one.
    pub(super) reads_from: Option<usize>,
    /// The offset from which the names declared next can be read, when it is after their own
    /// declaration: the end of the initializer of a local property.
    pub(super) visible_from: Option<usize>,
}

/// Walking the tree and opening scopes.
impl Walk {
    pub(super) fn new(builder: ScopeBuilder) -> Self {
        Self {
            builder,
            reads_from: None,
            visible_from: None,
        }
    }

    pub(super) fn finish(self) -> UnitScopes {
        self.builder.build()
    }

    /// Visits `node` and everything under it.
    pub(super) fn visit(&mut self, node: &SyntaxNode) {
        if SKIPPED.contains(&node.kind.as_str()) {
            return;
        }
        if !self.declaration(node) && !self.body(node) && !self.expression(node) {
            self.generic(node);
        }
    }

    /// Visits the children of `node` of `kind`.
    pub(super) fn visit_kind(&mut self, node: &SyntaxNode, kind: &str) {
        node.children
            .iter()
            .filter(|c| c.kind == kind)
            .for_each(|c| self.visit(c));
    }

    /// Visits every child of `node`.
    pub(super) fn generic(&mut self, node: &SyntaxNode) {
        node.children.iter().for_each(|child| self.visit(child));
    }

    /// Visits `node` in a new scope of `kind`, open when `open`.
    pub(super) fn scoped(&mut self, node: &SyntaxNode, kind: ScopeKind, open: bool) {
        let scope = self.builder.open(kind, node.span);
        if open {
            self.builder.mark_open(scope);
        }
        self.generic(node);
        self.builder.close();
    }
}

/// Declarations and references.
impl Walk {
    fn declaration(&mut self, node: &SyntaxNode) -> bool {
        match node.kind.as_str() {
            "importHeader" => self.import_header(node),
            "classDeclaration" | "objectDeclaration" => self.class_like(node),
            "companionObject" => self.companion(node),
            "classParameter" => self.class_parameter(node),
            "enumEntry" => self.enum_entry(node),
            "typeAlias" => self.type_alias(node),
            "functionDeclaration" => self.function(node),
            "secondaryConstructor" => self.scoped(node, ScopeKind::Function, false),
            "functionValueParameter" => self.value_parameter(node),
            _ => return false,
        }
        true
    }

    fn body(&mut self, node: &SyntaxNode) -> bool {
        match node.kind.as_str() {
            "propertyDeclaration" => self.property(node),
            "getter" | "setter" => self.accessor(node),
            "block" | "whenExpression" => self.scoped(node, ScopeKind::Block, false),
            "forExpression" => self.for_loop(node),
            "catchBlock" => self.catch_block(node),
            "functionLiteral" => self.lambda(node),
            "objectLiteral" => self.object_literal(node),
            _ => return false,
        }
        true
    }

    fn expression(&mut self, node: &SyntaxNode) -> bool {
        match node.kind.as_str() {
            "expression" => self.assignment(node),
            "postfixUnaryExpression" => self.postfix(node),
            "prefixUnaryExpression" => self.prefix(node),
            "postfixUnaryOperation" => self.operation(node),
            "atomicExpression" => self.atomic(node),
            "valueArgument" => self.visit_kind(node, "expression"),
            "callableReference" => self.callable_reference(node),
            "LineStrRef" | "MultiLineStrRef" => self.string_reference(node),
            _ => return false,
        }
        true
    }

    /// A `$name` in a string template reads the name, which follows the dollar sign.
    fn string_reference(&mut self, node: &SyntaxNode) {
        let text = leaf_text(node);
        let name = text.rsplit_once('$').map_or(text, |(_, name)| name);
        self.builder
            .reference(name, node.span, ReferenceAccess::Read);
    }

    /// The type position of `nav::pop` may be a value, so its first name is read; a name that no
    /// local declares resolves to nothing.
    fn callable_reference(&mut self, node: &SyntaxNode) {
        for user_type in node.children.iter().filter(|c| c.kind == "userType") {
            let name = user_type_name(user_type);
            let first = name.split('.').next().unwrap_or_default();
            if !first.is_empty() {
                self.builder
                    .reference(first, node.span, ReferenceAccess::Read);
            }
        }
        self.generic(node);
    }

    /// Declares the name of `name`, and writes it when `written`.
    pub(super) fn declare(
        &mut self,
        name: Option<&SyntaxNode>,
        kind: BindingKind,
        written: bool,
        flags: &BTreeSet<BindingFlag>,
    ) {
        let Some(name) = name else { return };
        let text = dotted(name);
        match self.visible_from {
            Some(from) => self.builder.declare_visible_from(&text, kind, name.span, flags.clone(), from),
            None => {
                self.builder.declare(&text, kind, name.span, flags.clone());
            }
        }
        if written {
            self.builder
                .reference(&text, name.span, ReferenceAccess::Write);
        }
    }
}

/// The first `simpleIdentifier` child of `node`.
pub(super) fn simple(node: &SyntaxNode) -> Option<&SyntaxNode> {
    child(node, "simpleIdentifier")
}

/// The first child of `node` of `kind`.
pub(super) fn child<'a>(node: &'a SyntaxNode, kind: &str) -> Option<&'a SyntaxNode> {
    node.children.iter().find(|c| c.kind == kind)
}

/// Whether `node` has a child of `kind`.
pub(super) fn has(node: &SyntaxNode, kind: &str) -> bool {
    child(node, kind).is_some()
}

/// Whether a child of `node` has the text `word`.
pub(super) fn has_text(node: &SyntaxNode, word: &str) -> bool {
    node.children.iter().any(|c| dotted(c) == word)
}

/// The dotted name of a user type, without its type arguments.
fn user_type_name(node: &SyntaxNode) -> String {
    node.children
        .iter()
        .filter(|c| c.kind == "simpleUserType")
        .map(|simple| {
            simple
                .children
                .iter()
                .filter(|c| c.kind == "simpleIdentifier")
                .map(dotted)
                .collect::<Vec<_>>()
                .join(".")
        })
        .collect::<Vec<_>>()
        .join(".")
}
