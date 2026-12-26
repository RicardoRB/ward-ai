//! The lexical scopes of a Swift file, as `SwiftScopeAnalysis` and `SwiftScopeWalk` build them:
//! types, functions, closures and blocks open scopes; declarations, parameters and patterns bind
//! names; plain identifiers read them and assignments write them.
pub(crate) mod expressions;
mod patterns;

use std::collections::BTreeSet;
use std::sync::Arc;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::{BuiltinNames, ScopeAnalysis};
use ward_analysis_api::domain::scope::{
    BindingFlag, BindingKind, ClassScopes, ImportOrigin, MODULE_ID, ReferenceAccess, ScopeBuilder, ScopeKind,
    UnitScopes,
};

/// The scopes of Swift files, over the builtin names of Swift.
#[derive(Clone)]
pub struct SwiftScopes {
    builtins: Arc<dyn BuiltinNames>,
}

impl SwiftScopes {
    /// The analysis over `builtins`.
    #[must_use]
    pub fn new(builtins: Arc<dyn BuiltinNames>) -> Self {
        Self { builtins }
    }
}

impl ScopeAnalysis for SwiftScopes {
    fn analyze(&self, _unit: &SourceUnit, tree: &SyntaxNode) -> Arc<UnitScopes> {
        let mut walk = Walk { builder: ScopeBuilder::new(tree.span, ClassScopes::Visible), open: vec![MODULE_ID], declaring: BindingKind::Constant, self_bound: false };
        walk.visit(tree);
        Arc::new(walk.builder.build())
    }

    fn builtins(&self, environments: &BTreeSet<String>) -> BTreeSet<String> {
        self.builtins.of(environments)
    }
}

const TYPES: [&str; 7] = [
    "struct_declaration",
    "class_declaration",
    "union_style_enum",
    "raw_value_style_enum",
    "protocol_declaration",
    "extension_declaration",
    "actor_declaration",
];
const SCOPED: [&str; 4] = ["code_block", "while_statement", "switch_case", "repeat_while_statement"];
const SKIPPED: [&str; 12] = [
    "type_",
    "type_annotation",
    "type_identifier",
    "attributes",
    "attribute",
    "declaration_modifiers",
    "generic_parameter_clause",
    "generic_argument_clause",
    "type_inheritance_clause",
    "generic_where_clause",
    "function_result",
    "label_identifier",
];
const FUNCTIONS: [&str; 4] = ["initializer_declaration", "macro_declaration", "deinitializer_declaration", "subscript_declaration"];
const NAMED_TYPES: [&str; 5] = ["struct_name", "class_name", "enum_name", "protocol_name", "actor_name"];
const IDENTIFIER: &str = "declaration_identifier";

pub(super) struct Walk {
    builder: ScopeBuilder,
    open: Vec<usize>,
    declaring: BindingKind,
    /// Whether a backticked ``self`` was declared before this point: only then does `self` read a binding.
    self_bound: bool,
}

/// Every token text below `node`, comments included, as `SwiftScopeWalk.text` joins them.
fn text(node: &SyntaxNode) -> String {
    if node.children.is_empty() {
        return node.fields.get("text").cloned().unwrap_or_default();
    }
    node.children.iter().map(text).collect()
}

/// The name `self` for the backticked ``self`` of ``guard let `self` = self``: `self` in the body reads it.
pub(crate) fn plain_self(name: String) -> String {
    if name == "`self`" { "self".to_owned() } else { name }
}

fn child<'a>(node: &'a SyntaxNode, kind: &str) -> Option<&'a SyntaxNode> {
    node.children.iter().find(|c| c.kind == kind)
}

fn flags(destructured: bool) -> BTreeSet<BindingFlag> {
    if destructured { BTreeSet::from([BindingFlag::Destructured]) } else { BTreeSet::new() }
}

/// Walking the tree and keeping the stack of scopes.
impl Walk {
    fn visit(&mut self, node: &SyntaxNode) {
        let kind = node.kind.as_str();
        match kind {
            "import_declaration" => self.import_declaration(node),
            "function_declaration" => self.function(node),
            "parameter" => self.parameter(node),
            "typealias_declaration" => self.type_alias(node),
            "union_style_enum_case" | "raw_value_style_enum_case" => {
                if let Some(name) = child(node, "enum_case_name") {
                    self.declare(name, BindingKind::Constant, false, false);
                }
            }
            "constant_declaration" => self.declaration(node, BindingKind::Constant),
            "variable_declaration" => self.declaration(node, BindingKind::Variable),
            "closure_expression" => self.closure(node),
            "closure_parameter_name" => self.declare(node, BindingKind::Parameter, false, false),
            "closure_parameter_clause_identifier_list" => {
                for name in node.children.iter().filter(|c| c.kind == IDENTIFIER) {
                    self.declare(name, BindingKind::Parameter, false, false);
                }
            }
            "setter_clause" | "willSet_clause" => self.accessor(node, "newValue"),
            "didSet_clause" => self.accessor(node, "oldValue"),
            _ => self.visit_more(node, kind),
        }
    }

    fn visit_more(&mut self, node: &SyntaxNode, kind: &str) {
        match kind {
            "pattern_initializer" => self.pattern_initializer(node),
            "optional_binding_condition" => self.optional_binding(node),
            "case_condition" => self.case_condition(node),
            "conditional_compilation_block" => self.conditional_block(node),
            "for_in_statement" => self.for_in(node),
            "catch_clause" => self.catch_clause(node),
            "if_statement" => self.if_statement(node),
            "expression" => self.expression(node),
            "primary_expression" => self.primary(node),
            "postfix_expression" => node.children.iter().filter(|c| c.kind != IDENTIFIER).for_each(|c| self.visit(c)),
            "string_literal" => self.string_literal(node),
            "pattern" => self.pattern(node, false, false),
            _ if TYPES.contains(&kind) => self.type_like(node),
            _ if SCOPED.contains(&kind) => self.scoped(node, ScopeKind::Block, false),
            _ if FUNCTIONS.contains(&kind) => self.scoped(node, ScopeKind::Function, false),
            _ if SKIPPED.contains(&kind) => {}
            _ => self.generic(node),
        }
    }

    fn generic(&mut self, node: &SyntaxNode) {
        node.children.iter().for_each(|c| self.visit(c));
    }

    fn open(&mut self, kind: ScopeKind, node: &SyntaxNode) -> usize {
        let id = self.builder.open(kind, node.span);
        self.open.push(id);
        id
    }

    fn close(&mut self) {
        self.builder.close();
        self.open.pop();
    }

    /// The scope around the current one, as `SwiftScopeStack.enclosing` gives it.
    fn enclosing(&self) -> usize {
        let n = self.open.len();
        if n >= 2 { self.open[n - 2] } else { self.open[n - 1] }
    }

    fn scoped(&mut self, node: &SyntaxNode, kind: ScopeKind, open: bool) {
        let scope = self.open(kind, node);
        if open {
            self.builder.mark_open(scope);
        }
        self.generic(node);
        self.close();
    }
}

/// Declaring and reading the names each construct introduces.
impl Walk {
    fn declare(&mut self, name: &SyntaxNode, kind: BindingKind, written: bool, destructured: bool) {
        let value = plain_self(text(name));
        self.self_bound |= value == "self";
        self.builder.declare(&value, kind, name.span, flags(destructured));
        if written {
            self.builder.reference(&value, name.span, ReferenceAccess::Write);
        }
    }

    fn read(&mut self, name: &SyntaxNode) {
        let value = text(name);
        // `$model` reads the projection of the property wrapper `model`.
        let read = value.strip_prefix('$').filter(|rest| rest.starts_with(|c: char| c.is_alphabetic() || c == '_')).unwrap_or(&value);
        self.builder.reference(read, name.span, ReferenceAccess::Read);
    }

    fn import_declaration(&mut self, node: &SyntaxNode) {
        let Some(path) = child(node, "import_path") else {
            return;
        };
        let segments: Vec<&SyntaxNode> = path.children.iter().filter(|c| c.kind == "import_path_identifier").collect();
        let (Some(first), Some(last)) = (segments.first(), segments.last()) else {
            return;
        };
        let bound = if child(node, "import_kind").is_some() { last } else { first };
        let origin = ImportOrigin { specifier: text(path), member: text(last), site: node.span };
        self.builder.declare_import(&text(bound), bound.span, origin, BTreeSet::new());
    }

    fn type_like(&mut self, node: &SyntaxNode) {
        if let Some(name) = node.children.iter().find(|c| NAMED_TYPES.contains(&c.kind.as_str())) {
            self.declare(name, BindingKind::Class, false, false);
        }
        let inherits = child(node, "type_inheritance_clause").is_some()
            || matches!(node.kind.as_str(), "extension_declaration" | "protocol_declaration");
        self.scoped(node, ScopeKind::Class, inherits);
    }

    fn function(&mut self, node: &SyntaxNode) {
        if let Some(name) = child(node, "function_name") {
            self.builder.declare(&text(name), BindingKind::Function, name.span, BTreeSet::new());
        }
        self.scoped(node, ScopeKind::Function, false);
    }

    fn parameter(&mut self, node: &SyntaxNode) {
        let name = child(node, "local_parameter_name").or_else(|| child(node, "external_parameter_name"));
        if let Some(name) = name
            && text(name) != "_"
        {
            self.declare(name, BindingKind::Parameter, false, false);
        }
        node.children.iter().filter(|c| c.kind == "default_argument_clause").for_each(|c| self.visit(c));
    }

    fn type_alias(&mut self, node: &SyntaxNode) {
        if let Some(name) = child(node, "typealias_name") {
            self.builder.declare(&text(name), BindingKind::Type, name.span, BTreeSet::from([BindingFlag::TypeOnly]));
        }
    }

    fn declaration(&mut self, node: &SyntaxNode, kind: BindingKind) {
        let outer = std::mem::replace(&mut self.declaring, kind);
        match child(node, "variable_name") {
            None => self.generic(node),
            Some(name) => {
                self.declare(name, kind, false, false);
                node.children.iter().filter(|c| *c != name).for_each(|c| self.visit(c));
            }
        }
        self.declaring = outer;
    }

    fn accessor(&mut self, node: &SyntaxNode, implicit: &str) {
        self.open(ScopeKind::Function, node);
        match child(node, "setter_name").and_then(|named| child(named, IDENTIFIER)) {
            Some(name) => self.declare(name, BindingKind::Parameter, false, false),
            None if child(node, "setter_name").is_none() => {
                self.builder.declare(implicit, BindingKind::Parameter, node.span, BTreeSet::new());
            }
            None => {}
        }
        node.children.iter().filter(|c| c.kind == "code_block").for_each(|c| self.visit(c));
        self.close();
    }

    fn closure(&mut self, node: &SyntaxNode) {
        let scope = self.open(ScopeKind::Lambda, node);
        if child(node, "closure_signature").is_none() {
            self.builder.mark_open(scope);
        }
        self.generic(node);
        self.close();
    }
}
