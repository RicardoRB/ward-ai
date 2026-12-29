//! What a file declares, for `swift-redundant-nil-coalescing`: its scopes, the written types of
//! its values and functions, and the part of a scope where a name bound there can be read.
use super::nil_types::TypeNames;
use super::trees::{child, compact, leaves, token};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::SyntaxNode;

/// What the file says about the type of an expression.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Optionality {
    Single,
    Double,
    Unknown,
}

/// A region a name can be declared in.
pub(super) struct Scope {
    pub(super) parent: Option<usize>,
    /// The type this scope is the body of.
    pub(super) type_: Option<TypeScope>,
    /// Whether it is a function, which may run after the locals around it are declared.
    pub(super) function: bool,
}

/// The type a scope is the body of.
pub(super) struct TypeScope {
    /// The name as the declaration writes it.
    pub(super) name: String,
    /// The names of the types around it and its own, which tell it from another of the same name.
    pub(super) path: String,
}

/// The offsets a name bound by a statement or a local can be read between.
#[derive(Debug, Clone, Copy)]
pub(super) struct Reach {
    pub(super) from: usize,
    pub(super) to: usize,
}

/// A declaration of a name: the scope it is in, its written type, if it has one, and its reach,
/// none when the whole scope reads it.
#[derive(Clone, Copy)]
pub(super) struct Binding<'a> {
    pub(super) scope: usize,
    pub(super) type_: Option<&'a SyntaxNode>,
    pub(super) reach: Option<Reach>,
}

/// An expression that may read a declaration.
#[derive(Debug, Clone, Copy)]
pub(super) struct Read {
    pub(super) scope: usize,
    pub(super) offset: usize,
}

/// Where the walk of the tree is: the scope, and the reach of what is bound here.
#[derive(Clone, Copy)]
struct Place {
    scope: usize,
    reach: Option<Reach>,
}

/// The declarations of one file and the expressions that may read them.
pub(super) struct Declarations<'a> {
    pub(super) scopes: Vec<Scope>,
    pub(super) values: BTreeMap<String, Vec<Binding<'a>>>,
    pub(super) functions: BTreeMap<String, Vec<Binding<'a>>>,
    /// The paths of the types that have supertypes or an extension.
    pub(super) open_types: BTreeSet<String>,
    expressions: Vec<(&'a SyntaxNode, usize)>,
    pub(super) types: TypeNames<'a>,
}

const TYPE_DECLARATIONS: [&str; 7] = [
    "class_declaration",
    "struct_declaration",
    "extension_declaration",
    "actor_declaration",
    "union_style_enum",
    "raw_value_style_enum",
    "protocol_declaration",
];
const BLOCKS: [&str; 11] = [
    "code_block",
    "closure_expression",
    "switch_case",
    "catch_clause",
    "function_declaration",
    "initializer_declaration",
    "subscript_declaration",
    "protocol_method_declaration",
    "setter_clause",
    "willSet_clause",
    "didSet_clause",
];

impl<'a> Declarations<'a> {
    pub(super) fn of(root: &'a SyntaxNode) -> Self {
        let mut declarations = Self {
            scopes: vec![Scope { parent: None, type_: None, function: false }],
            values: BTreeMap::new(),
            functions: BTreeMap::new(),
            open_types: BTreeSet::new(),
            expressions: Vec::new(),
            types: TypeNames::of(root),
        };
        declarations.visit(root, Place { scope: 0, reach: None });
        declarations
    }

    /// Every `expression` node of the file with the scope it is in.
    pub(super) fn expressions(&self) -> &[(&'a SyntaxNode, usize)] {
        &self.expressions
    }

    fn visit(&mut self, node: &'a SyntaxNode, mut place: Place) {
        place.reach = self.reach_in(node, place);
        self.declare(node, place);
        let inner = self.open_scope(node, place);
        for child in &node.children {
            self.visit(child, inner);
        }
    }

    /// The reach of what `node` and the nodes below it bind.
    fn reach_in(&self, node: &SyntaxNode, place: Place) -> Option<Reach> {
        let end = node.span.end_offset();
        match node.kind.as_str() {
            "if_statement" | "while_statement" => body_reach(node),
            "for_in_statement" => loop_reach(node),
            "guard_statement" => Some(Reach { from: end, to: usize::MAX }),
            // a later condition and the body read the names of this one, but not after `guard`
            "condition" => place.reach.map(|reach| if reach.to == usize::MAX { reach } else { Reach { from: end, ..reach } }),
            "pattern_initializer" | "variable_declaration" if self.is_block(place.scope) => Some(Reach { from: end, to: usize::MAX }),
            _ => place.reach,
        }
    }

    /// Whether the scope is a block, whose locals are read only after they are declared.
    fn is_block(&self, scope: usize) -> bool {
        scope != 0 && self.scopes[scope].type_.is_none()
    }

    fn open_scope(&mut self, node: &'a SyntaxNode, place: Place) -> Place {
        let kind = node.kind.as_str();
        let of_type = TYPE_DECLARATIONS.contains(&kind);
        if !of_type && !BLOCKS.contains(&kind) {
            return place;
        }
        let type_ = if of_type { self.type_scope(node, place.scope) } else { None };
        self.scopes.push(Scope { parent: Some(place.scope), type_, function: kind == "function_declaration" });
        let inner = Place { scope: self.scopes.len() - 1, reach: None };
        self.implicit_names(node, inner);
        inner
    }

    /// The type `node` declares or extends, inside the scope `parent`. Marks it open when it has
    /// supertypes or `node` is an extension.
    fn type_scope(&mut self, node: &SyntaxNode, parent: usize) -> Option<TypeScope> {
        let name = declared_type_name(node)?;
        let own = child(node, "type_identifier").map_or_else(|| name.clone(), qualified_name);
        let path = match &self.scopes[parent].type_ {
            Some(outer) => format!("{}.{own}", outer.path),
            // a type local to a block is not the type of that name anywhere else
            None if parent != 0 => format!("{parent}:{own}"),
            None => own,
        };
        if node.kind == "extension_declaration" || child(node, "type_inheritance_clause").is_some() {
            self.open_types.insert(path.clone());
        }
        Some(TypeScope { name, path })
    }

    /// The names the language binds by itself in a `catch`, a setter and an observer.
    fn implicit_names(&mut self, node: &'a SyntaxNode, place: Place) {
        let implicit = match node.kind.as_str() {
            "catch_clause" if child(node, "pattern").is_none() => "error",
            "setter_clause" | "willSet_clause" if child(node, "setter_name").is_none() => "newValue",
            "didSet_clause" if child(node, "setter_name").is_none() => "oldValue",
            _ => return,
        };
        self.add_value(implicit.to_owned(), None, place);
    }

    fn declare(&mut self, node: &'a SyntaxNode, place: Place) {
        match node.kind.as_str() {
            "expression" => self.expressions.push((node, place.scope)),
            "function_declaration" | "protocol_method_declaration" => self.function(node, place.scope),
            "parameter" => self.parameter(node, place),
            "pattern" => self.pattern(node, place),
            // `case let name?` binds a name that no `pattern` node holds
            "optional_pattern" => self.bind(child(node, "identifier_pattern"), None, place),
            "variable_declaration" | "protocol_property_declaration" => {
                self.bind(child(node, "variable_name"), written_type(node), place);
            }
            "closure_parameter" => self.bind(child(node, "closure_parameter_name"), written_type(node), place),
            "closure_parameter_clause_identifier_list" | "setter_name" => self.bind_all(node, place),
            "capture_list_item" => self.capture(node, place),
            _ => {}
        }
    }

    fn function(&mut self, node: &'a SyntaxNode, scope: usize) {
        let Some(name) = child(node, "function_name") else { return };
        let result = child(node, "function_signature")
            .and_then(|signature| child(signature, "function_result"))
            .and_then(|result| child(result, "type_"));
        self.functions.entry(compact(name)).or_default().push(Binding { scope, type_: result, reach: None });
    }

    fn parameter(&mut self, node: &'a SyntaxNode, place: Place) {
        let name = child(node, "local_parameter_name").or_else(|| child(node, "external_parameter_name"));
        // a variadic parameter is an array of the written type, not a value of it
        let type_ = written_type(node).filter(|_| child(node, "range_operator").is_none());
        self.bind(name, type_, place);
    }

    fn pattern(&mut self, node: &'a SyntaxNode, place: Place) {
        self.bind(child(node, "identifier_pattern"), written_type(node), place);
    }

    /// A captured name is a new value: `[weak delegate]` even makes it optional.
    fn capture(&mut self, node: &'a SyntaxNode, place: Place) {
        let operand = child(node, "expression").and_then(|expression| child(expression, "prefix_expression"));
        if let Some(operand) = operand {
            self.bind_all(operand, place);
        }
    }

    fn bind_all(&mut self, node: &'a SyntaxNode, place: Place) {
        for leaf in leaves(node).into_iter().filter_map(token) {
            self.add_value(leaf.to_owned(), None, place);
        }
    }

    fn bind(&mut self, name: Option<&SyntaxNode>, type_: Option<&'a SyntaxNode>, place: Place) {
        if let Some(name) = name {
            self.add_value(compact(name), type_, place);
        }
    }

    fn add_value(&mut self, name: String, type_: Option<&'a SyntaxNode>, place: Place) {
        let binding = Binding { scope: place.scope, type_, reach: place.reach };
        self.values.entry(name).or_default().push(binding);
    }
}

/// The body of an `if` or a `while`; each condition moves the start to its own end.
fn body_reach(statement: &SyntaxNode) -> Option<Reach> {
    let body = child(statement, "code_block")?;
    Some(Reach { from: body.span.start_offset(), to: body.span.end_offset() })
}

/// What follows the sequence of a `for`: its `where` clause and its body.
fn loop_reach(statement: &SyntaxNode) -> Option<Reach> {
    let sequence = child(statement, "expression")?;
    Some(Reach { from: sequence.span.end_offset(), to: statement.span.end_offset() })
}

/// The name of a `type_identifier`, its generic arguments left out: `A.B`.
fn qualified_name(identifier: &SyntaxNode) -> String {
    let parts = identifier.children.iter().filter_map(|part| match part.kind.as_str() {
        "type_identifier" => Some(qualified_name(part)),
        "type_name" => child(part, "declaration_identifier").map(compact),
        _ => None,
    });
    parts.collect::<Vec<_>>().join(".")
}

fn written_type(node: &SyntaxNode) -> Option<&SyntaxNode> {
    child(node, "type_annotation").and_then(|annotation| child(annotation, "type_"))
}

fn declared_type_name(node: &SyntaxNode) -> Option<String> {
    ["class_name", "struct_name", "enum_name", "protocol_name", "actor_name", "type_identifier"]
        .iter()
        .find_map(|kind| child(node, kind))
        .map(compact)
}
