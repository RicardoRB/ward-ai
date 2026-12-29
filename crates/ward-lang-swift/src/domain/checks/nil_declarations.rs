//! What a file declares, for `swift-redundant-nil-coalescing`: the written types of its values and
//! functions, where each is visible, and whether a written type is one optional or two.
use super::nil_coalescing::Name;
use super::nil_types::{Member, TypeNames};
use super::trees::{child, compact, descendants, leaves, token};
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::SyntaxNode;

/// What the file says about the type of an expression.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Optionality {
    Single,
    Double,
    Unknown,
}

/// A region a name can be declared in.
struct Scope {
    parent: Option<usize>,
    /// The name of the type this scope is the body of.
    type_name: Option<String>,
    /// Whether that type may have members the file does not show: it has supertypes or is extended.
    open: bool,
}

/// A declaration of a name: the scope it is in and its written type, if it has one.
#[derive(Clone, Copy)]
struct Binding<'a> {
    scope: usize,
    type_: Option<&'a SyntaxNode>,
}

/// The declarations of one file and the expressions that may read them.
pub(super) struct Declarations<'a> {
    scopes: Vec<Scope>,
    values: BTreeMap<String, Vec<Binding<'a>>>,
    functions: BTreeMap<String, Vec<Binding<'a>>>,
    expressions: Vec<(&'a SyntaxNode, usize)>,
    types: TypeNames<'a>,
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
/// The types whose members an array or a set has.
const COLLECTIONS: [&str; 8] = [
    "Array",
    "Set",
    "Sequence",
    "Collection",
    "MutableCollection",
    "BidirectionalCollection",
    "RandomAccessCollection",
    "RangeReplaceableCollection",
];
const BLOCKS: [&str; 7] = [
    "code_block",
    "closure_expression",
    "switch_case",
    "function_declaration",
    "initializer_declaration",
    "subscript_declaration",
    "protocol_method_declaration",
];

impl<'a> Declarations<'a> {
    pub(super) fn of(root: &'a SyntaxNode) -> Self {
        let mut declarations = Self {
            scopes: vec![Scope { parent: None, type_name: None, open: false }],
            values: BTreeMap::new(),
            functions: BTreeMap::new(),
            expressions: Vec::new(),
            types: TypeNames::of(root),
        };
        declarations.visit(root, 0);
        declarations
    }

    /// Every `expression` node of the file with the scope it is in.
    pub(super) fn expressions(&self) -> &[(&'a SyntaxNode, usize)] {
        &self.expressions
    }

    fn visit(&mut self, node: &'a SyntaxNode, scope: usize) {
        self.declare(node, scope);
        let inner = self.open_scope(node, scope);
        for child in &node.children {
            self.visit(child, inner);
        }
    }

    fn open_scope(&mut self, node: &SyntaxNode, scope: usize) -> usize {
        let kind = node.kind.as_str();
        let of_type = TYPE_DECLARATIONS.contains(&kind);
        if !of_type && !BLOCKS.contains(&kind) {
            return scope;
        }
        let type_name = if of_type { declared_type_name(node) } else { None };
        let open = of_type && (kind == "extension_declaration" || !descendants(node, "type_inheritance_clause").is_empty());
        self.scopes.push(Scope { parent: Some(scope), type_name, open });
        self.scopes.len() - 1
    }

    fn declare(&mut self, node: &'a SyntaxNode, scope: usize) {
        match node.kind.as_str() {
            "expression" => self.expressions.push((node, scope)),
            "function_declaration" | "protocol_method_declaration" => self.function(node, scope),
            "parameter" => self.parameter(node, scope),
            "pattern" => self.pattern(node, scope),
            // `case let name?` binds a name that no `pattern` node holds
            "optional_pattern" => self.bind(child(node, "identifier_pattern"), None, scope),
            "variable_declaration" | "protocol_property_declaration" => {
                self.bind(child(node, "variable_name"), written_type(node), scope);
            }
            "closure_parameter" => self.bind(child(node, "closure_parameter_name"), written_type(node), scope),
            "closure_parameter_clause_identifier_list" | "setter_name" => self.bind_all(node, scope),
            "capture_list_item" => self.capture(node, scope),
            _ => {}
        }
    }

    fn function(&mut self, node: &'a SyntaxNode, scope: usize) {
        let Some(name) = child(node, "function_name") else { return };
        let result = child(node, "function_signature")
            .and_then(|signature| child(signature, "function_result"))
            .and_then(|result| child(result, "type_"));
        self.functions.entry(compact(name)).or_default().push(Binding { scope, type_: result });
    }

    fn parameter(&mut self, node: &'a SyntaxNode, scope: usize) {
        let name = child(node, "local_parameter_name").or_else(|| child(node, "external_parameter_name"));
        // a variadic parameter is an array of the written type, not a value of it
        let type_ = written_type(node).filter(|_| child(node, "range_operator").is_none());
        self.bind(name, type_, scope);
    }

    fn pattern(&mut self, node: &'a SyntaxNode, scope: usize) {
        self.bind(child(node, "identifier_pattern"), written_type(node), scope);
    }

    /// A captured name is a new value: `[weak delegate]` even makes it optional.
    fn capture(&mut self, node: &'a SyntaxNode, scope: usize) {
        let operand = child(node, "expression").and_then(|expression| child(expression, "prefix_expression"));
        if let Some(operand) = operand {
            self.bind_all(operand, scope);
        }
    }

    fn bind_all(&mut self, node: &'a SyntaxNode, scope: usize) {
        for leaf in leaves(node).into_iter().filter_map(token) {
            self.values.entry(leaf.to_owned()).or_default().push(Binding { scope, type_: None });
        }
    }

    fn bind(&mut self, name: Option<&SyntaxNode>, type_: Option<&'a SyntaxNode>, scope: usize) {
        if let Some(name) = name {
            self.values.entry(compact(name)).or_default().push(Binding { scope, type_ });
        }
    }

    /// What the value `name` is, read in `scope`.
    pub(super) fn value(&self, name: Name<'_>, scope: usize) -> Optionality {
        self.agreed(name, scope, |type_| self.types.depth(type_))
    }

    /// What a subscript of the value `name` is.
    pub(super) fn element(&self, name: Name<'_>, scope: usize) -> Optionality {
        self.agreed(name, scope, |type_| self.types.element(type_))
    }

    /// What `member` of the value `name` is. Unknown when the file gives the collection types a
    /// member of that name itself.
    pub(super) fn member(&self, name: Name<'_>, member: Member, scope: usize) -> Optionality {
        if self.extends_collections(member.name()) {
            return Optionality::Unknown;
        }
        self.agreed(name, scope, |type_| self.types.member(type_, member))
    }

    fn extends_collections(&self, member: &str) -> bool {
        let declared = [&self.values, &self.functions].into_iter().filter_map(|names| names.get(member));
        declared.flatten().any(|binding| {
            let owner = self.scopes[binding.scope].type_name.as_deref();
            owner.is_some_and(|owner| COLLECTIONS.contains(&owner.trim_start_matches("Swift.")))
        })
    }

    /// The answer every declaration of the name gives. Unknown when they differ, when one has no
    /// written type, when the language binds the name by itself, or when none is visible here.
    fn agreed(&self, name: Name<'_>, scope: usize, answer: impl Fn(&SyntaxNode) -> Optionality) -> Optionality {
        if matches!(name.text, "newValue" | "oldValue" | "error") {
            return Optionality::Unknown;
        }
        let Some(bindings) = self.values.get(name.text) else { return Optionality::Unknown };
        if !bindings.iter().any(|binding| self.visible(binding.scope, scope, name.on_self)) {
            return Optionality::Unknown;
        }
        let mut answers = bindings.iter().map(|binding| binding.type_.map_or(Optionality::Unknown, &answer));
        let first = answers.next().unwrap_or(Optionality::Unknown);
        if answers.all(|other| other == first) { first } else { Optionality::Unknown }
    }

    /// What a call of `name` returns: known only when the file has one function of that name in
    /// reach and nothing else takes the name.
    pub(super) fn result(&self, name: Name<'_>, scope: usize) -> Optionality {
        if self.values.contains_key(name.text) || self.types.declares(name.text) {
            return Optionality::Unknown;
        }
        let Some([function]) = self.functions.get(name.text).map(Vec::as_slice) else { return Optionality::Unknown };
        let top_level = function.scope == 0;
        // a member inherited by the caller's type would win over a function outside it
        if top_level && (name.on_self || self.enclosing_types(scope).any(|outer| outer.open)) {
            return Optionality::Unknown;
        }
        if !self.visible(function.scope, scope, name.on_self) {
            return Optionality::Unknown;
        }
        function.type_.map_or(Optionality::Unknown, |type_| self.types.depth(type_))
    }

    /// Whether a declaration in `declared` is in reach of a read in `scope`: it is around the read,
    /// or it is a member of a type the read is in. `self.name` reads a member only.
    fn visible(&self, declared: usize, scope: usize, on_self: bool) -> bool {
        let member_of = self.scopes[declared].type_name.as_deref();
        if on_self {
            return member_of.is_some() && self.enclosing_types(scope).next().and_then(|t| t.type_name.as_deref()) == member_of;
        }
        self.chain(scope).any(|outer| outer == declared)
            || member_of.is_some() && self.enclosing_types(scope).any(|outer| outer.type_name.as_deref() == member_of)
    }

    /// `scope` and the scopes around it, innermost first.
    fn chain(&self, scope: usize) -> impl Iterator<Item = usize> + '_ {
        std::iter::successors(Some(scope), |&inner| self.scopes[inner].parent)
    }

    fn enclosing_types(&self, scope: usize) -> impl Iterator<Item = &Scope> {
        self.chain(scope).map(|outer| &self.scopes[outer]).filter(|outer| outer.type_name.is_some())
    }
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
