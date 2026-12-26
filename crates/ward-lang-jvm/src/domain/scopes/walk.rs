//! Walks a Java syntax tree and records its scopes.

use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::scope::{
    BindingFlag, BindingKind, ImportOrigin, MODULE_ID, ReferenceAccess, ScopeBuilder, ScopeKind,
    UnitScopes,
};

const TYPE_DECLARATIONS: [&str; 4] = [
    "classDeclaration",
    "interfaceDeclaration",
    "enumDeclaration",
    "recordDeclaration",
];
const METHODS: [&str; 4] = [
    "methodDeclaration",
    "interfaceCommonBodyDeclaration",
    "constructorDeclaration",
    "compactConstructorDeclaration",
];
const DECLARATOR_ID: &str = "variableDeclaratorId";
const IDENTIFIER: &str = "identifier";
const EXPRESSION: &str = "expression";

/// The text of the leaves below `node`.
pub(super) fn text(node: &SyntaxNode) -> String {
    ward_analysis_engine::domain::check::text(node)
}

pub(super) fn child<'a>(node: &'a SyntaxNode, kind: &str) -> Option<&'a SyntaxNode> {
    node.children.iter().find(|c| c.kind == kind)
}

pub(super) fn identifier_of(node: &SyntaxNode) -> Option<&SyntaxNode> {
    child(node, IDENTIFIER)
}

fn has_terminal(node: &SyntaxNode, written: &str) -> bool {
    node.children
        .iter()
        .any(|c| c.children.is_empty() && c.fields.get("text").is_some_and(|t| t == written))
}

/// The state of one walk: the builder and what the enclosing declarations say.
pub(super) struct Walk {
    pub(super) builder: ScopeBuilder,
    final_member: bool,
    final_local: bool,
    pub(super) in_pattern: bool,
}

/// Walking the tree and opening scopes.
impl Walk {
    pub(super) fn new(builder: ScopeBuilder) -> Self {
        Self {
            builder,
            final_member: false,
            final_local: false,
            in_pattern: false,
        }
    }

    pub(super) fn finish(self) -> UnitScopes {
        self.builder.build()
    }

    pub(super) fn visit(&mut self, node: &SyntaxNode) {
        let kind = node.kind.as_str();
        if TYPE_DECLARATIONS.contains(&kind) {
            return self.type_declaration(node);
        }
        if METHODS.contains(&kind) {
            return self.scoped(node, ScopeKind::Function);
        }
        match kind {
            "importDeclaration" => self.import_declaration(node),
            "annotation" => {}
            "classBodyDeclaration" | "interfaceBodyDeclaration" => self.member(node),
            "variableDeclarator" => self.declarator(node),
            "constantDeclarator" => self.constant(node),
            "localVariableDeclaration" => self.local_variable(node),
            "recordComponent" => self.declare_opt(
                identifier_of(node),
                BindingKind::Variable,
                true,
                false,
                false,
            ),
            _ => self.visit_more(node),
        }
    }

    fn visit_more(&mut self, node: &SyntaxNode) {
        match node.kind.as_str() {
            "enumConstant" => self.enum_constant(node),
            "classCreatorRest" => self.anonymous_class(node),
            "formalParameter" => self.parameter(node),
            "block" => self.scoped(node, ScopeKind::Block),
            "statement" => self.statement(node),
            "enhancedForControl" => self.enhanced_for(node),
            "catchClause" => self.catch_clause(node),
            "resource" => self.resource(node),
            "lambdaExpression" => self.lambda(node),
            EXPRESSION => self.expression(node),
            "primary" => self.primary(node),
            "methodCall" => self.method_call(node),
            "pattern" => self.pattern(node),
            "switchLabeledRule" | "switchLabel" => self.switch_rule(node),
            _ => self.generic(node),
        }
    }

    pub(super) fn generic(&mut self, node: &SyntaxNode) {
        node.children.iter().for_each(|c| self.visit(c));
    }

    fn scoped(&mut self, node: &SyntaxNode, kind: ScopeKind) {
        self.builder.open(kind, node.span);
        self.generic(node);
        self.builder.close();
    }
}

/// Declarations of types, members and variables.
impl Walk {
    fn import_declaration(&mut self, node: &SyntaxNode) {
        let Some(name) = child(node, "qualifiedName") else {
            return;
        };
        if has_terminal(node, "*") {
            if has_terminal(node, "static") {
                self.builder.mark_open(MODULE_ID);
            }
            return;
        }
        let Some(last) = name.children.iter().rev().find(|c| c.kind == IDENTIFIER) else {
            return;
        };
        let origin = ImportOrigin {
            specifier: text(name),
            member: text(last),
            site: node.span,
        };
        self.builder
            .declare_import(&text(last), last.span, origin, BTreeSet::new());
    }

    fn type_declaration(&mut self, node: &SyntaxNode) {
        if let Some(name) = identifier_of(node) {
            self.builder
                .declare(&text(name), BindingKind::Class, name.span, BTreeSet::new());
        }
        let scope = self.builder.open(ScopeKind::Class, node.span);
        let supertype = node
            .children
            .iter()
            .any(|c| c.kind == "typeList" || c.kind == "typeType");
        if node.kind != "classDeclaration" || supertype {
            self.builder.mark_open(scope);
        }
        self.generic(node);
        self.builder.close();
    }

    fn member(&mut self, node: &SyntaxNode) {
        self.final_member = node
            .children
            .iter()
            .any(|c| c.kind == "modifier" && text(c) == "final");
        self.generic(node);
        self.final_member = false;
    }

    fn declarator(&mut self, node: &SyntaxNode) {
        let name = child(node, DECLARATOR_ID).and_then(identifier_of);
        let constant = self.final_member || self.final_local;
        let kind = if constant {
            BindingKind::Constant
        } else {
            BindingKind::Variable
        };
        let pattern = self.in_pattern;
        self.declare_opt(name, kind, constant, node.children.len() > 1, pattern);
        node.children
            .iter()
            .filter(|p| p.kind != DECLARATOR_ID)
            .for_each(|p| self.visit(p));
    }

    fn constant(&mut self, node: &SyntaxNode) {
        self.declare_opt(
            identifier_of(node),
            BindingKind::Constant,
            true,
            true,
            false,
        );
        node.children
            .iter()
            .filter(|p| p.kind != IDENTIFIER)
            .for_each(|p| self.visit(p));
    }

    pub(super) fn declare_opt(
        &mut self,
        name: Option<&SyntaxNode>,
        kind: BindingKind,
        constant: bool,
        written: bool,
        destructured: bool,
    ) {
        let Some(name) = name else { return };
        let mut flags = BTreeSet::new();
        if constant {
            flags.insert(BindingFlag::Const);
        }
        if destructured {
            flags.insert(BindingFlag::Destructured);
        }
        let written_name = text(name);
        self.builder.declare(&written_name, kind, name.span, flags);
        if written {
            self.builder
                .reference(&written_name, name.span, ReferenceAccess::Write);
        }
    }

    fn local_variable(&mut self, node: &SyntaxNode) {
        self.final_local = node
            .children
            .iter()
            .any(|c| c.kind == "variableModifier" && text(c) == "final");
        if let Some(name) = identifier_of(node) {
            node.children
                .iter()
                .filter(|c| c.kind == EXPRESSION)
                .for_each(|c| self.visit(c));
            let kind = if self.final_local {
                BindingKind::Constant
            } else {
                BindingKind::Variable
            };
            let constant = self.final_local;
            self.declare_opt(Some(name), kind, constant, true, false);
        } else {
            self.generic(node);
        }
        self.final_local = false;
    }

    fn enum_constant(&mut self, node: &SyntaxNode) {
        self.declare_opt(
            identifier_of(node),
            BindingKind::Constant,
            true,
            false,
            false,
        );
        node.children
            .iter()
            .filter(|c| c.kind != IDENTIFIER)
            .for_each(|c| self.visit(c));
    }

    fn anonymous_class(&mut self, node: &SyntaxNode) {
        for part in &node.children {
            if part.kind == "classBody" {
                let scope = self.builder.open(ScopeKind::Class, part.span);
                self.builder.mark_open(scope);
                self.generic(part);
                self.builder.close();
            } else {
                self.visit(part);
            }
        }
    }
}

/// Statements that declare names.
impl Walk {
    fn statement(&mut self, node: &SyntaxNode) {
        let parts = &node.children;
        let scoped = parts
            .iter()
            .any(|p| p.kind == "forControl" || p.kind == "resourceSpecification")
            || parts.first().is_some_and(|p| text(p) == "switch");
        if scoped {
            self.scoped(node, ScopeKind::Block);
        } else {
            self.generic(node);
        }
    }

    fn enhanced_for(&mut self, node: &SyntaxNode) {
        node.children
            .iter()
            .filter(|p| p.kind == EXPRESSION)
            .for_each(|p| self.visit(p));
        let id = child(node, DECLARATOR_ID).and_then(identifier_of);
        self.declare_opt(id, BindingKind::Variable, false, true, true);
    }

    fn catch_clause(&mut self, node: &SyntaxNode) {
        self.builder.open(ScopeKind::Block, node.span);
        self.declare_opt(
            identifier_of(node),
            BindingKind::Parameter,
            false,
            false,
            false,
        );
        node.children
            .iter()
            .filter(|p| p.kind == "block")
            .for_each(|p| self.visit(p));
        self.builder.close();
    }

    fn resource(&mut self, node: &SyntaxNode) {
        let name = child(node, DECLARATOR_ID).map_or_else(|| identifier_of(node), identifier_of);
        node.children
            .iter()
            .filter(|p| p.kind == EXPRESSION)
            .for_each(|p| self.visit(p));
        self.declare_opt(name, BindingKind::Variable, false, true, true);
    }
}

/// Parameters and lambdas.
impl Walk {
    fn parameter(&mut self, node: &SyntaxNode) {
        let id = child(node, DECLARATOR_ID);
        if let Some(id) = id {
            self.declare_opt(
                identifier_of(id),
                BindingKind::Parameter,
                false,
                false,
                false,
            );
        }
    }

    fn lambda(&mut self, node: &SyntaxNode) {
        self.builder.open(ScopeKind::Lambda, node.span);
        for part in &node.children {
            if part.kind == "lambdaParameters" {
                self.lambda_parameters(part);
            } else {
                self.visit(part);
            }
        }
        self.builder.close();
    }

    fn lambda_parameters(&mut self, node: &SyntaxNode) {
        for part in &node.children {
            if part.kind == IDENTIFIER {
                self.declare_opt(Some(part), BindingKind::Parameter, false, false, false);
            } else {
                self.lambda_typed(part);
            }
        }
    }

    fn lambda_typed(&mut self, node: &SyntaxNode) {
        if node.kind == DECLARATOR_ID || node.kind == "lambdaLVTIParameter" {
            self.declare_opt(
                identifier_of(node),
                BindingKind::Parameter,
                false,
                false,
                false,
            );
        } else {
            node.children.iter().for_each(|c| self.lambda_typed(c));
        }
    }
}
