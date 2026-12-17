//! Walks a TypeScript or JavaScript syntax tree and records its scopes. `var` and function
//! declarations hoist to the enclosing function; `let`, `const` and classes belong to their block;
//! a function, an arrow function and a `catch` clause open scopes of their own. Names appear only
//! where the grammar puts an expression, a type reference or a declaration, so a property key, a
//! member name and a label are never references.

use super::names::{is_shorthand, name_of};
use crate::domain::syntax::parts;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::scope::{MODULE_ID, ScopeBuilder, ScopeKind, UnitScopes};

const FUNCTIONS: [&str; 10] = [
    "functionDeclaration",
    "generatorFunctionDeclaration",
    "anonymousFunction",
    "arrowFunctionDeclaration",
    "generatorMethod",
    "methodDefinition",
    "constructorDeclaration",
    "getAccessor",
    "setAccessor",
    "propertyMemberDeclaration",
];
const PARAMETERS: [&str; 5] = [
    "formalParameterArg",
    "lastFormalParameterArg",
    "requiredParameter",
    "optionalParameter",
    "restParameter",
];
const TYPE_POSITIONS: [&str; 8] = [
    "typeAnnotation",
    "typeArguments",
    "typeGeneric",
    "typeReference",
    "implementsClause",
    "interfaceExtendsClause",
    "objectType",
    "type_",
];

/// The state of one walk.
pub(super) struct Walk {
    pub(super) builder: ScopeBuilder,
    /// Whether the declarations being walked are exported.
    pub(super) exporting: bool,
    /// Whether the function being walked is the value of an expression.
    pub(super) expression_function: bool,
    /// Whether the parameters being walked belong to a signature without a body.
    pub(super) signature: bool,
    /// The scope of the innermost conditional type being read.
    pub(super) conditional_scope: Option<usize>,
    /// How many `declare` module or global blocks enclose the node being walked.
    pub(super) ambient: usize,
    /// The block scopes of the namespaces being walked: what they export is exported.
    pub(super) namespaces: Vec<usize>,
    imports: Vec<Span>,
}

impl Walk {
    pub(super) const fn new(builder: ScopeBuilder, imports: Vec<Span>) -> Self {
        Self {
            builder,
            exporting: false,
            expression_function: false,
            signature: false,
            conditional_scope: None,
            ambient: 0,
            namespaces: Vec::new(),
            imports,
        }
    }

    /// Whether `scope` is one whose `export` declarations leave the unit or its namespace.
    pub(super) fn exports_from(&self, scope: usize) -> bool {
        scope == MODULE_ID || self.namespaces.last() == Some(&scope)
    }

    pub(super) fn finish(self) -> UnitScopes {
        self.builder.build()
    }

    /// Visits `node` and everything under it.
    pub(super) fn visit(&mut self, node: &SyntaxNode) {
        if self.imports.iter().any(|site| within(site, &node.span)) {
            return;
        }
        let kind = node.kind.as_str();
        if FUNCTIONS.contains(&kind) {
            self.function_like(node);
        } else if PARAMETERS.contains(&kind) {
            self.parameter(node);
        } else if TYPE_POSITIONS.contains(&kind) {
            self.types(node);
        } else {
            self.statement_or_expression(node);
        }
    }

    fn statement_or_expression(&mut self, node: &SyntaxNode) {
        match node.kind.as_str() {
            "singleExpression" => self.expression(node),
            "exportAliasName" => self.exported_name(node),
            "typeName" => self.type_name(node),
            "typeQuery" => self.type_query(node),
            "predefinedType" => self.predefined_type(node),
            "jsxElementName" => self.jsx_element_name(node),
            "block" | "caseBlock" => self.scoped(node, ScopeKind::Block),
            "importStatement" => {}
            "propertyAssignment" => self.property_assignment(node),
            "typeParameters" => self.declare_type_parameters(node),
            _ => self.declaration(node),
        }
    }

    fn declaration(&mut self, node: &SyntaxNode) {
        match node.kind.as_str() {
            "iterationStatement" => self.loop_statement(node),
            "variableDeclarationList" | "variableStatement" => self.variable_statement(node),
            "usingDeclaration" => self.using_declaration(node),
            "catchProduction" => self.catch_clause(node),
            "singleVariableDeclaration" | "forVariableDeclarationList" => {
                self.loop_declaration(node);
            }
            "classDeclaration" | "classExpression" => self.class_declaration(node),
            "interfaceDeclaration" | "typeAliasDeclaration" | "enumDeclaration" => {
                self.type_declaration(node);
            }
            "namespaceDeclaration" => self.namespace_declaration(node),
            "exportStatement" => self.export_statement(node),
            "exportFromBlock" => self.export_from_block(node),
            "arrowFunctionParameters" => self.arrow_parameters(node),
            "withStatement" => self.with_statement(node),
            _ => self.generic(node),
        }
    }

    /// A shorthand property `{ id }` reads the variable it names; any other property is a method,
    /// or a keyed value that is visited.
    fn property_assignment(&mut self, node: &SyntaxNode) {
        let name = if is_shorthand(node) {
            name_of(parts(node)[0])
        } else {
            None
        };
        match name {
            Some(name) => self.read(name),
            None => self.function_like(node),
        }
    }

    pub(super) fn generic(&mut self, node: &SyntaxNode) {
        for child in &node.children {
            self.visit(child);
        }
    }

    pub(super) fn scoped(&mut self, node: &SyntaxNode, kind: ScopeKind) {
        self.builder.open(kind, node.span);
        self.generic(node);
        self.builder.close();
    }
}

const fn within(outer: &Span, inner: &Span) -> bool {
    outer.start_offset() <= inner.start_offset() && inner.end_offset() <= outer.end_offset()
}
