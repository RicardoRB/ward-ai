//! The scopes of a C# file: types, members, parameters, locals, loop, query and pattern
//! variables, and the uses of simple names. Type names (`type_`) and member names are not uses.

use crate::domain::syntax::{self, ASSIGNMENT_PARTS, IDENTIFIER, child, children, has_token, name, sole_descendant, text};
use std::collections::BTreeSet;
use std::sync::Arc;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::{BuiltinNames, ScopeAnalysis};
use ward_analysis_api::domain::scope::{
    BindingFlag, BindingKind, ClassScopes, ImportOrigin, ReferenceAccess, ScopeBuilder, ScopeKind,
    UnitScopes,
};

/// The scope analysis of C# files over the names C# provides without a declaration.
pub struct CSharpScopes {
    builtins: Arc<dyn BuiltinNames>,
}

impl CSharpScopes {
    /// The analysis over `builtins`.
    #[must_use]
    pub fn new(builtins: Arc<dyn BuiltinNames>) -> Self {
        Self { builtins }
    }

    /// The scopes of `tree`, without the builtins.
    #[must_use]
    pub fn of(tree: &SyntaxNode) -> UnitScopes {
        let mut walk = Walk {
            builder: ScopeBuilder::new(tree.span, ClassScopes::Visible),
            partial: false,
        };
        walk.visit(tree);
        walk.builder.build()
    }
}

impl ScopeAnalysis for CSharpScopes {
    fn analyze(&self, _unit: &SourceUnit, tree: &SyntaxNode) -> Arc<UnitScopes> {
        Arc::new(Self::of(tree))
    }

    fn builtins(&self, environments: &BTreeSet<String>) -> BTreeSet<String> {
        self.builtins.of(environments)
    }
}

const BLOCKS: &[&str] = &[
    "block",
    "namespace_declaration",
    "for_statement",
    "using_statement",
    "if_statement",
    "while_statement",
    "switch_section",
    "switch_expression_arm",
    "specific_catch_clause",
    "query_expression",
];
const FUNCTIONS: &[&str] = &[
    "constructor_declaration",
    "finalizer_declaration",
    "operator_declaration",
    "indexer_declaration",
    "delegate_declaration",
];
const TYPES: &[&str] = &[
    "class_declaration",
    "struct_declaration",
    "union_declaration",
    "record_declaration",
    "interface_declaration",
];
const PARAMETERS: &[&str] = &[
    "parameter",
    "explicit_anonymous_function_parameter",
    "implicit_anonymous_function_parameter",
];
const RANGE_VARIABLES: &[&str] =
    &["from_clause", "let_clause", "join_clause", "join_into_clause", "query_continuation"];
const EXPRESSION_VARIABLES: &[&str] =
    &["single_variable_designation", "declaration_expression", "deconstruction_element"];

struct Walk {
    builder: ScopeBuilder,
    partial: bool,
}

impl Walk {
    fn visit(&mut self, node: &SyntaxNode) {
        let kind = node.kind.as_str();
        match kind {
            "type_" | "member_name" => {}
            "foreach_statement" => self.foreach(node),
            "lambda_expression" | "anonymous_method_expression" => {
                self.scoped(node, ScopeKind::Lambda, false);
            }
            "type_declaration" | "member_declaration" => self.declaration(node),
            "enum_declaration" => self.enum_type(node),
            "extension_declaration" => self.scoped(node, ScopeKind::Class, true),
            "type_parameter_declaration" => self.type_parameter(node),
            "method_declaration" | "local_function_declaration" => self.method(node),
            "property_declaration" | "event_declaration" => self.property(node),
            "accessor_declaration" => self.accessor(node),
            "variable_declarator" | "local_variable_declarator" => {
                self.declarator(node, BindingKind::Variable);
            }
            "constant_declarator" | "enum_member_declaration" => {
                self.declarator(node, BindingKind::Constant);
            }
            "exception_specifier" => {
                if let Some(found) = name(node) {
                    self.declare(found, BindingKind::Parameter, false, None);
                }
            }
            "labeled_statement" => {
                if let Some(statement) = child(node, "statement") {
                    self.visit(statement);
                }
            }
            "using_directive" => self.using_directive(node),
            "goto_statement" => self.visit_unnamed(node),
            "simple_name" => self.simple_name(node),
            "expression" => self.expression(node),
            _ => self.other(node, kind),
        }
    }

    fn other(&mut self, node: &SyntaxNode, kind: &str) {
        if BLOCKS.contains(&kind) {
            self.scoped(node, ScopeKind::Block, false);
        } else if FUNCTIONS.contains(&kind) {
            self.scoped(node, ScopeKind::Function, false);
        } else if TYPES.contains(&kind) {
            self.type_(node);
        } else if PARAMETERS.contains(&kind) {
            self.parameter(node);
        } else if RANGE_VARIABLES.contains(&kind) {
            self.range_variables(node);
        } else if EXPRESSION_VARIABLES.contains(&kind) {
            self.expression_variable(node);
        } else {
            self.generic(node);
        }
    }

    fn generic(&mut self, node: &SyntaxNode) {
        for c in &node.children {
            self.visit(c);
        }
    }

    /// Visits the children of `node` that are not its own `identifier`.
    fn visit_unnamed(&mut self, node: &SyntaxNode) {
        for c in node.children.iter().filter(|c| c.kind != IDENTIFIER) {
            self.visit(c);
        }
    }

    fn scoped(&mut self, node: &SyntaxNode, kind: ScopeKind, open: bool) {
        let scope = self.builder.open(kind, node.span);
        if open {
            self.builder.mark_open(scope);
        }
        self.generic(node);
        self.builder.close();
    }

    fn declare(
        &mut self,
        name: &SyntaxNode,
        kind: BindingKind,
        written: bool,
        flag: Option<BindingFlag>,
    ) {
        let spelled = text(name);
        self.builder.declare(&spelled, kind, name.span, flag.into_iter().collect());
        if written {
            self.builder.reference(&spelled, name.span, ReferenceAccess::Write);
        }
    }
}

/// Declaring types and their members.
impl Walk {
    fn declaration(&mut self, node: &SyntaxNode) {
        self.partial = node
            .children
            .iter()
            .any(|c| c.kind == "modifier" && text(c) == "partial");
        self.generic(node);
        self.partial = false;
    }

    fn type_(&mut self, node: &SyntaxNode) {
        let open = self.partial || child(node, "class_base").is_some();
        if let Some(found) = name(node) {
            self.declare(found, BindingKind::Class, false, None);
        }
        self.partial = false;
        self.scoped(node, ScopeKind::Class, open);
    }

    fn enum_type(&mut self, node: &SyntaxNode) {
        if let Some(found) = name(node) {
            self.declare(found, BindingKind::Class, false, None);
        }
        self.scoped(node, ScopeKind::Class, self.partial);
        self.partial = false;
    }

    fn type_parameter(&mut self, node: &SyntaxNode) {
        if let Some(found) = child(node, "type_parameter").and_then(name) {
            self.declare(found, BindingKind::Type, false, None);
        }
        for attributes in children(node, "attributes") {
            self.visit(attributes);
        }
    }

    fn method(&mut self, node: &SyntaxNode) {
        let found = if node.kind == "local_function_declaration" {
            name(node)
        } else {
            child(node, "member_name").and_then(|m| children(m, IDENTIFIER).last())
        };
        if let Some(found) = found {
            self.declare(found, BindingKind::Function, false, Some(BindingFlag::Hoisted));
        }
        self.scoped(node, ScopeKind::Function, false);
    }

    fn property(&mut self, node: &SyntaxNode) {
        if let Some(found) = child(node, "member_name").and_then(|m| children(m, IDENTIFIER).last()) {
            self.declare(found, BindingKind::Variable, false, None);
        }
        self.generic(node);
    }

    fn accessor(&mut self, node: &SyntaxNode) {
        let keyword = child(node, "accessor_keyword").map(text).unwrap_or_default();
        self.builder.open(ScopeKind::Function, node.span);
        if matches!(keyword.as_str(), "set" | "init" | "add" | "remove") {
            self.builder.declare("value", BindingKind::Parameter, node.span, BTreeSet::new());
        }
        if matches!(keyword.as_str(), "get" | "set" | "init") {
            self.builder.declare("field", BindingKind::Variable, node.span, BTreeSet::new());
        }
        self.generic(node);
        self.builder.close();
    }

    fn parameter(&mut self, node: &SyntaxNode) {
        if let Some(found) = name(node) {
            self.declare(found, BindingKind::Parameter, false, None);
        }
        for c in node.children.iter().filter(|c| c.kind != "type_" && c.kind != IDENTIFIER) {
            self.visit(c);
        }
    }
}

/// Declaring variables and imports, and reading names.
impl Walk {
    fn declarator(&mut self, node: &SyntaxNode, kind: BindingKind) {
        let initialized = has_token(node, "=");
        if let Some(found) = name(node) {
            self.declare(found, kind, initialized, None);
        }
        self.visit_unnamed(node);
    }

    fn foreach(&mut self, node: &SyntaxNode) {
        self.builder.open(ScopeKind::Block, node.span);
        if let Some(found) = name(node) {
            self.declare(found, BindingKind::Variable, false, Some(BindingFlag::Destructured));
        }
        self.visit_unnamed(node);
        self.builder.close();
    }

    fn range_variables(&mut self, node: &SyntaxNode) {
        for found in children(node, IDENTIFIER) {
            self.declare(found, BindingKind::Variable, true, Some(BindingFlag::Destructured));
        }
        self.visit_unnamed(node);
    }

    fn expression_variable(&mut self, node: &SyntaxNode) {
        let found = name(node).or_else(|| child(node, "designation").and_then(name));
        if let Some(found) = found {
            self.declare(found, BindingKind::Variable, true, Some(BindingFlag::Destructured));
        }
        self.generic(node);
    }

    fn using_directive(&mut self, node: &SyntaxNode) {
        if let (Some(alias), Some(target)) = (name(node), child(node, "type_")) {
            let origin = ImportOrigin {
                specifier: text(target),
                member: String::new(),
                site: target.span,
            };
            self.builder
                .declare_import(&text(alias), alias.span, origin, BTreeSet::new());
        }
    }

    fn simple_name(&mut self, node: &SyntaxNode) {
        if let Some(found) = name(node) {
            self.builder.reference(&text(found), found.span, ReferenceAccess::Read);
        }
        self.visit_unnamed(node);
    }

    /// A plain assignment writes its target without reading it; a compound one does both.
    fn expression(&mut self, node: &SyntaxNode) {
        let target = (node.children.len() == ASSIGNMENT_PARTS)
            .then(|| sole_descendant(&node.children[0], "simple_name").and_then(name))
            .flatten();
        let Some(target) = target else {
            self.generic(node);
            return;
        };
        if syntax::text(&node.children[1]) != "=" {
            self.visit(&node.children[0]);
        }
        self.builder.reference(&text(target), target.span, ReferenceAccess::Write);
        self.visit(&node.children[2]);
    }
}
