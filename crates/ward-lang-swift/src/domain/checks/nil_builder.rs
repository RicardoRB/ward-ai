//! The walk that fills the `Declarations` of a file: it opens the scopes and records what each
//! node declares.
use super::nil_declarations::{Binding, Declarations, Reach, Scope, TypeScope};
use super::nil_type_names::collect;
use super::trees::{child, compact, leaves, token};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::SyntaxNode;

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

/// Where the walk of the tree is: the scope, and the reach of what is bound here.
#[derive(Clone, Copy)]
struct Place {
    scope: usize,
    reach: Option<Reach>,
}

/// The declarations of the file that `root` is.
pub(super) fn build(root: &SyntaxNode) -> Declarations<'_> {
    let mut walker = Walker {
        declarations: Declarations {
            scopes: vec![Scope { parent: None, type_: None, function: false }],
            values: BTreeMap::new(),
            functions: BTreeMap::new(),
            open_types: BTreeSet::new(),
            expressions: Vec::new(),
            types: collect(root),
        },
    };
    walker.visit(root, Place { scope: 0, reach: None });
    walker.declarations
}

struct Walker<'a> {
    declarations: Declarations<'a>,
}

impl<'a> Walker<'a> {
    fn visit(&mut self, node: &'a SyntaxNode, mut place: Place) {
        place.reach = reach_in(node, place, self.is_block(place.scope));
        self.binder(place).declare(node);
        let inner = self.open_scope(node, place);
        for child in &node.children {
            self.visit(child, inner);
        }
    }

    fn binder(&mut self, place: Place) -> Binder<'_, 'a> {
        Binder { declarations: &mut self.declarations, place }
    }

    /// Whether the scope is a block, whose locals are read only after they are declared.
    fn is_block(&self, scope: usize) -> bool {
        scope != 0 && self.declarations.scopes[scope].type_.is_none()
    }

    fn open_scope(&mut self, node: &'a SyntaxNode, place: Place) -> Place {
        let kind = node.kind.as_str();
        let of_type = TYPE_DECLARATIONS.contains(&kind);
        if !of_type && !BLOCKS.contains(&kind) {
            return place;
        }
        let type_ = if of_type { self.type_scope(node, place.scope) } else { None };
        let scopes = &mut self.declarations.scopes;
        scopes.push(Scope { parent: Some(place.scope), type_, function: kind == "function_declaration" });
        let inner = Place { scope: scopes.len() - 1, reach: None };
        if let Some(name) = implicit_name(node) {
            self.binder(inner).add_value(name.to_owned(), None);
        }
        inner
    }

    /// The type `node` declares or extends, inside the scope `parent`. Marks it open when it has
    /// supertypes or `node` is an extension.
    fn type_scope(&mut self, node: &SyntaxNode, parent: usize) -> Option<TypeScope> {
        let name = declared_type_name(node)?;
        let own = child(node, "type_identifier").map_or_else(|| name.clone(), qualified_name);
        let path = match &self.declarations.scopes[parent].type_ {
            Some(outer) => format!("{}.{own}", outer.path),
            // a type local to a block is not the type of that name anywhere else
            None if parent != 0 => format!("{parent}:{own}"),
            None => own,
        };
        if node.kind == "extension_declaration" || child(node, "type_inheritance_clause").is_some() {
            self.declarations.open_types.insert(path.clone());
        }
        Some(TypeScope { name, path })
    }
}

/// Records the names that are bound at one place.
struct Binder<'d, 'a> {
    declarations: &'d mut Declarations<'a>,
    place: Place,
}

impl<'a> Binder<'_, 'a> {
    fn declare(&mut self, node: &'a SyntaxNode) {
        match node.kind.as_str() {
            "expression" => self.declarations.expressions.push((node, self.place.scope)),
            "function_declaration" | "protocol_method_declaration" => self.function(node),
            "parameter" => self.parameter(node),
            "pattern" => self.bind(child(node, "identifier_pattern"), written_type(node)),
            // `case let name?` binds a name that no `pattern` node holds
            "optional_pattern" => self.bind(child(node, "identifier_pattern"), None),
            "variable_declaration" | "protocol_property_declaration" => {
                self.bind(child(node, "variable_name"), written_type(node));
            }
            "closure_parameter" => self.bind(child(node, "closure_parameter_name"), written_type(node)),
            "closure_parameter_clause_identifier_list" | "setter_name" => self.bind_all(node),
            "capture_list_item" => self.capture(node),
            _ => {}
        }
    }

    fn function(&mut self, node: &'a SyntaxNode) {
        let Some(name) = child(node, "function_name") else { return };
        let result = child(node, "function_signature")
            .and_then(|signature| child(signature, "function_result"))
            .and_then(|result| child(result, "type_"));
        let binding = Binding { scope: self.place.scope, type_: result, reach: None };
        self.declarations.functions.entry(compact(name)).or_default().push(binding);
    }

    fn parameter(&mut self, node: &'a SyntaxNode) {
        let name = child(node, "local_parameter_name").or_else(|| child(node, "external_parameter_name"));
        // a variadic parameter is an array of the written type, not a value of it
        let type_ = written_type(node).filter(|_| child(node, "range_operator").is_none());
        self.bind(name, type_);
    }

    /// A captured name is a new value: `[weak delegate]` even makes it optional.
    fn capture(&mut self, node: &'a SyntaxNode) {
        let operand = child(node, "expression").and_then(|expression| child(expression, "prefix_expression"));
        if let Some(operand) = operand {
            self.bind_all(operand);
        }
    }

    fn bind_all(&mut self, node: &'a SyntaxNode) {
        for leaf in leaves(node).into_iter().filter_map(token) {
            self.add_value(leaf.to_owned(), None);
        }
    }

    fn bind(&mut self, name: Option<&SyntaxNode>, type_: Option<&'a SyntaxNode>) {
        if let Some(name) = name {
            self.add_value(compact(name), type_);
        }
    }

    fn add_value(&mut self, name: String, type_: Option<&'a SyntaxNode>) {
        let binding = Binding { scope: self.place.scope, type_, reach: self.place.reach };
        self.declarations.values.entry(name).or_default().push(binding);
    }
}

/// The reach of what `node` and the nodes below it bind, in a scope that is a block or not.
fn reach_in(node: &SyntaxNode, place: Place, in_block: bool) -> Option<Reach> {
    let end = node.span.end_offset();
    match node.kind.as_str() {
        "if_statement" | "while_statement" => body_reach(node),
        "for_in_statement" => loop_reach(node),
        "guard_statement" => Some(Reach { from: end, to: usize::MAX }),
        // a later condition and the body read the names of this one, but not after `guard`
        "condition" => place.reach.map(|reach| if reach.to == usize::MAX { reach } else { Reach { from: end, ..reach } }),
        "pattern_initializer" | "variable_declaration" if in_block => Some(Reach { from: end, to: usize::MAX }),
        _ => place.reach,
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

/// The name the language binds by itself in a `catch`, a setter or an observer.
fn implicit_name(node: &SyntaxNode) -> Option<&'static str> {
    match node.kind.as_str() {
        "catch_clause" if child(node, "pattern").is_none() => Some("error"),
        "setter_clause" | "willSet_clause" if child(node, "setter_name").is_none() => Some("newValue"),
        "didSet_clause" if child(node, "setter_name").is_none() => Some("oldValue"),
        _ => None,
    }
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
