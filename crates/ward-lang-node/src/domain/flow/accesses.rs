//! The accesses of the local variables and parameters of one body, as `NodeAccesses` and
//! `NodeScopes` find them. A name resolves to the innermost declaration in scope; a name that
//! resolves to none (a global, a property, a name of another body) is not recorded.

use super::sites::identity;
use super::syntax::{SKIPPED, bindings, is_name, leaf_of, modifies, parameter_list};
use crate::domain::syntax::text;
use std::collections::{HashMap, HashSet};
use ward_analysis_api::domain::ir::{AccessKind, Span, SyntaxNode, VariableAccess};

/// Nodes that bind a name of their own, so the body is walked for captures of outer names.
pub(super) const CAPTURERS: [&str; 7] = [
    "functionDeclaration",
    "anonymousFunction",
    "arrowFunctionDeclaration",
    "methodDefinition",
    "propertyMemberDeclaration",
    "classDeclaration",
    "classExpression",
];

/// Property keys and labels, which name no variable.
const NAMELESS: [&str; 4] = [
    "propertyName",
    "labelledStatement",
    "breakStatement",
    "continueStatement",
];

/// The block scopes of one body, each mapping its names to their declarations.
pub(super) struct Scopes {
    scopes: Vec<HashMap<String, Span>>,
}

impl Scopes {
    fn new() -> Self {
        Self {
            scopes: vec![HashMap::new()],
        }
    }

    /// Declares a name in the innermost scope and returns the access that declares it.
    pub(super) fn declare(&mut self, name: &SyntaxNode, kind: AccessKind) -> VariableAccess {
        let written = text(name);
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(written.clone(), name.span);
        }
        VariableAccess {
            name: written.into(),
            kind,
            span: name.span,
            declaration: name.span,
        }
    }

    /// The declaration of a name, when a local of this body declares it.
    pub(super) fn resolve(&self, name: &str) -> Option<Span> {
        self.scopes
            .iter()
            .rev()
            .find_map(|scope| scope.get(name).copied())
    }

    /// Records an access of a name that some declaration of this body declares.
    pub(super) fn access(
        &self,
        kind: AccessKind,
        name: &SyntaxNode,
        span: Span,
        found: &mut Vec<VariableAccess>,
    ) {
        let written = text(name);
        if let Some(declaration) = self.resolve(&written) {
            found.push(VariableAccess {
                name: written.into(),
                kind,
                span,
                declaration,
            });
        }
    }

    /// A write that no statement makes and a read of it, so that the value the name held before no
    /// longer reaches the next statements; none when the name is not bound in this body.
    pub(super) fn clean(&self, name: &str, span: Span) -> Vec<VariableAccess> {
        let Some(declaration) = self.resolve(name) else {
            return Vec::new();
        };
        [AccessKind::Write, AccessKind::Read]
            .into_iter()
            .map(|kind| VariableAccess {
                name: name.into(),
                kind,
                span,
                declaration,
            })
            .collect()
    }
}

/// The accesses of one body.
pub(super) struct Accesses {
    pub(super) scopes: Scopes,
    pub(super) skipped: HashSet<usize>,
}

impl Accesses {
    /// The accesses of a body with no declaration yet.
    pub(super) fn new() -> Self {
        Self {
            scopes: Scopes::new(),
            skipped: HashSet::new(),
        }
    }

    /// Excludes a node that the lowering added as a node of its own block.
    pub(super) fn skip(&mut self, node: &SyntaxNode) {
        self.skipped.insert(identity(node));
    }

    /// The accesses of `node`, in evaluation order.
    pub(super) fn of(&mut self, node: &SyntaxNode) -> Vec<VariableAccess> {
        let mut found = Vec::new();
        self.walk(node, &mut found);
        found
    }

    pub(super) fn walk(&mut self, node: &SyntaxNode, found: &mut Vec<VariableAccess>) {
        if self.skipped.contains(&identity(node))
            || SKIPPED.contains(&node.kind.as_str())
            || NAMELESS.contains(&node.kind.as_str())
        {
            return;
        }
        match node.kind.as_str() {
            "variableStatement" => self.variable_statement(node, found),
            "usingDeclaration" => self.using_declaration(node, found),
            "variableDeclarationList"
            | "singleVariableDeclaration"
            | "forVariableDeclarationList" => {
                self.declaration_list(node, modifies(node), found);
            }
            "singleExpression" => self.single_expression(node, found),
            "propertyAssignment" => self.property_assignment(node, found),
            _ => self.other_node(node, found),
        }
    }

    fn other_node(&mut self, node: &SyntaxNode, found: &mut Vec<VariableAccess>) {
        if is_name(&node.kind) {
            self.read(leaf_of(node), found);
        } else if CAPTURERS.contains(&node.kind.as_str()) {
            self.captures(node, found);
            self.declare_function_name(node);
        } else {
            self.walk_children(node, found);
        }
    }

    pub(super) fn walk_children(&mut self, node: &SyntaxNode, found: &mut Vec<VariableAccess>) {
        for child in &node.children {
            self.walk(child, found);
        }
    }
}

/// Entering scopes and binding parameters.
impl Accesses {
    /// Opens a block scope.
    pub(super) fn enter_scope(&mut self) {
        self.scopes.scopes.push(HashMap::new());
    }

    /// Closes the innermost block scope.
    pub(super) fn exit_scope(&mut self) {
        self.scopes.scopes.pop();
    }

    /// Declares the parameters of a function and returns their entry accesses.
    pub(super) fn parameters(&mut self, function: Option<&SyntaxNode>) -> Vec<VariableAccess> {
        let Some(list) = function.and_then(parameter_list) else {
            return Vec::new();
        };
        bindings(list)
            .into_iter()
            .map(|leaf| self.scopes.declare(leaf, AccessKind::Parameter))
            .collect()
    }

    /// Writes the names a for-in or for-of binding declares.
    pub(super) fn loop_binding(&self, binding: &SyntaxNode) -> Vec<VariableAccess> {
        let mut found = Vec::new();
        for name in bindings(binding) {
            self.scopes
                .access(AccessKind::Write, name, name.span, &mut found);
        }
        found
    }

    /// Declares the names of a catch parameter and writes them.
    pub(super) fn catch_parameter(
        &mut self,
        parameter: Option<&SyntaxNode>,
    ) -> Vec<VariableAccess> {
        let mut found = Vec::new();
        for name in parameter.map(bindings).unwrap_or_default() {
            found.push(self.scopes.declare(name, AccessKind::Declare));
            self.scopes
                .access(AccessKind::Write, name, name.span, &mut found);
        }
        found
    }
}
