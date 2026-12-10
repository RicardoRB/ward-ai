//! Functions, methods and their parameters. A function declaration binds its name in the enclosing
//! scope; a named function expression binds it in its own scope; a signature without a body opens
//! a scope whose parameters exist only for the type checker.

use super::walk::Walk;
use crate::domain::syntax::{first_of, parts, text};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::scope::{BindingFlag, BindingKind, MODULE_ID, ScopeKind};

const DECLARATIONS: [&str; 2] = ["functionDeclaration", "generatorFunctionDeclaration"];
const METHODS: [&str; 5] = [
    "methodDefinition",
    "generatorMethod",
    "constructorDeclaration",
    "getAccessor",
    "setAccessor",
];
const PATTERN_HOLDERS: [&str; 8] = [
    "assignable",
    "identifierOrPattern",
    "identifier",
    "identifierName",
    "singleExpression",
    "arrayLiteral",
    "objectLiteral",
    "bindingPattern",
];

fn has_body(found: &[&SyntaxNode]) -> bool {
    first_of(found, "functionBody").is_some() || first_of(found, "arrowFunctionBody").is_some()
}

fn is_arrow(node: &SyntaxNode, found: &[&SyntaxNode]) -> bool {
    node.kind == "arrowFunctionDeclaration" || first_of(found, "arrowFunctionParameters").is_some()
}

fn is_declaration(node: &SyntaxNode) -> bool {
    DECLARATIONS.contains(&node.kind.as_str())
}

/// Whether the `declare` keyword is among `found`.
pub(super) fn is_declared(found: &[&SyntaxNode]) -> bool {
    found
        .iter()
        .any(|part| part.children.is_empty() && text(part) == "declare")
}

fn is_method_signature(node: &SyntaxNode) -> bool {
    METHODS.contains(&node.kind.as_str())
        || node.kind == "propertyMemberDeclaration"
        && first_of(&parts(node), "callSignature").is_some()
}

fn is_property_modifier(part: &SyntaxNode) -> bool {
    part.kind == "accessibilityModifier" || text(part) == "readonly"
}

impl Walk {
    pub(super) fn function_like(&mut self, node: &SyntaxNode) {
        let found = parts(node);
        if !has_body(&found) {
            self.bodyless(node);
            return;
        }
        let declaration = is_declaration(node) && !self.expression_function;
        self.expression_function = false;
        let name = first_of(&found, "identifier");
        if let Some(name) = name.filter(|_| declaration) {
            self.declare_function_name(name);
        }
        let kind = if is_arrow(node, &found) {
            ScopeKind::Lambda
        } else {
            ScopeKind::Function
        };
        self.builder.open(kind, node.span);
        if let Some(name) = name.filter(|_| !declaration && is_declaration(node)) {
            self.builder.declare(
                &text(name),
                BindingKind::Function,
                name.span,
                BTreeSet::new(),
            );
        }
        self.generic(node);
        self.builder.close();
    }

    fn bodyless(&mut self, node: &SyntaxNode) {
        let signature =
            is_method_signature(node) || is_declaration(node) && !self.expression_function;
        self.expression_function = node.kind == "anonymousFunction";
        if signature {
            self.declare_ambient(node);
            self.builder.open(ScopeKind::Function, node.span);
            self.signature = true;
            self.generic(node);
            self.signature = false;
            self.builder.close();
        } else {
            self.generic(node);
        }
        self.expression_function = false;
    }

    /// An ambient function has no body, so its name is declared at its signature, once.
    fn declare_ambient(&mut self, node: &SyntaxNode) {
        let found = parts(node);
        let Some(name) = first_of(&found, "identifier").filter(|_| is_declaration(node)) else {
            return;
        };
        let ambient = self.ambient > 0 || is_declared(&found);
        if ambient && !self.builder.declares(self.builder.current(), &text(name)) {
            self.declare_function_name(name);
        }
    }

    fn declare_function_name(&mut self, name: &SyntaxNode) {
        let mut flags = BTreeSet::from([BindingFlag::Hoisted]);
        if self.exporting && self.builder.current() == MODULE_ID {
            flags.insert(BindingFlag::Exported);
        }
        self.builder
            .declare(&text(name), BindingKind::Function, name.span, flags);
    }

    pub(super) fn parameter(&mut self, node: &SyntaxNode) {
        let found = parts(node);
        let property = found.iter().any(|part| is_property_modifier(part));
        let flags = self.parameter_flags(property);
        let mut declared = false;
        for part in found {
            if !declared && PATTERN_HOLDERS.contains(&part.kind.as_str()) {
                declared = true;
                let scope = self.builder.current();
                self.declare_pattern(part, scope, BindingKind::Parameter, &flags, false);
            } else {
                self.visit(part);
            }
        }
    }

    fn parameter_flags(&self, property: bool) -> BTreeSet<BindingFlag> {
        if self.signature {
            BTreeSet::from([BindingFlag::TypeOnly])
        } else if property {
            BTreeSet::from([BindingFlag::ParameterProperty])
        } else {
            BTreeSet::new()
        }
    }

    pub(super) fn arrow_parameters(&mut self, node: &SyntaxNode) {
        let found = parts(node);
        if first_of(&found, "formalParameterList").is_some() {
            self.generic(node);
            return;
        }
        for part in found.into_iter().filter(|part| text(part) != "=>") {
            let scope = self.builder.current();
            self.declare_pattern(part, scope, BindingKind::Parameter, &BTreeSet::new(), false);
        }
    }
}
