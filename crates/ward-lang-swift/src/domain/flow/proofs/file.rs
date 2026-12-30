//! What a file says about the names a proof reads: which binding a name is, the constant tables,
//! the names that are strings, the enums of strings and the names the file declares itself.

use super::conditions::{is_literal, literal_text};
use crate::domain::checks::trees::{child, children, compact};
use crate::domain::flow::syntax::text;
use std::collections::{HashMap, HashSet};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::scope::{BindingKind, ReferenceAccess, UnitScopes};

const TYPE_DECLARATIONS: [&str; 6] = [
    "class_declaration",
    "struct_declaration",
    "extension_declaration",
    "protocol_declaration",
    "raw_value_style_enum",
    "union_style_enum",
];

/// The facts of one file.
#[derive(Debug, Default)]
pub struct File {
    /// The binding that each reference reads, by the start of the reference: the start of its
    /// declaration.
    names: HashMap<usize, usize>,
    /// The `let` names bound to a table of literals.
    constants: HashSet<usize>,
    /// The names that the file says are strings.
    strings: HashSet<usize>,
    /// The enums of strings that nothing in the file gives another `rawValue`.
    enums: HashSet<String>,
    /// The functions and properties that the file declares.
    declared: HashSet<String>,
    /// The functions of the project that a bare call of this file can mean.
    globals: HashSet<String>,
    /// Every read of a local or a parameter, with its declaration, in the order of their starts.
    reads: Vec<(Span, Span)>,
}

/// What the walk of a file collects besides its facts.
#[derive(Default)]
struct Collected {
    /// The parameters of functions, which only an `inout` can change.
    parameters: HashSet<usize>,
    /// Whether a type of a name writes its own `rawValue`.
    own_values: HashMap<String, bool>,
    /// How often each name is declared outside a body.
    members: HashMap<String, usize>,
    /// The constants declared outside a body, with their names.
    shared: Vec<(usize, String)>,
}

impl File {
    pub(crate) fn of(tree: &SyntaxNode, scopes: &UnitScopes, globals: HashSet<String>) -> Self {
        let mut file = Self { globals, ..Self::default() };
        let mut found = Collected::default();
        file.collect(tree, false, &mut found);
        for reference in scopes.references() {
            let Some(binding) = &reference.resolved else { continue };
            let start = binding.declaration.start_offset();
            let local = matches!(binding.kind, BindingKind::Variable | BindingKind::Constant | BindingKind::Parameter);
            if local && reference.access == ReferenceAccess::Read {
                file.reads.push((reference.span, binding.declaration));
            }
            let constant = binding.kind == BindingKind::Constant;
            if constant || binding.kind == BindingKind::Parameter && found.parameters.contains(&start) {
                file.names.insert(reference.span.start_offset(), start);
            }
        }
        file.reads.sort_by_key(|(span, _)| span.start_offset());
        file.enums.retain(|name| !found.own_values.get(name).copied().unwrap_or(false));
        // a member of an extension hides a global of its name, so one declaration is all a name may have
        for (start, name) in &found.shared {
            if found.members.get(name).copied().unwrap_or_default() > 1 {
                file.constants.remove(start);
            }
        }
        file
    }

    /// The reads that begin within `body`.
    pub(super) fn reads_in(&self, body: Span) -> &[(Span, Span)] {
        let from = self.reads.partition_point(|(span, _)| span.start_offset() < body.start_offset());
        let to = self.reads.partition_point(|(span, _)| span.start_offset() <= body.end_offset());
        &self.reads[from..to]
    }

    /// The declaration of the immutable local or parameter that `node` only reads.
    pub(super) fn name(&self, node: &SyntaxNode) -> Option<usize> {
        let name = plain_name(node)?;
        self.names.get(&name.span.start_offset()).copied()
    }

    pub(super) fn is_string(&self, name: usize) -> bool {
        self.strings.contains(&name)
    }

    pub(super) fn declares(&self, name: &str) -> bool {
        self.declared.contains(name) || self.globals.contains(name)
    }

    pub(super) fn is_string_enum(&self, name: &str) -> bool {
        self.enums.contains(name)
    }

    /// Whether `node` is a table of literals: written in place, or a `let` that holds one, or the
    /// keys of one.
    pub(super) fn is_constant_collection(&self, node: &SyntaxNode) -> bool {
        if literal_table(node) {
            return true;
        }
        if let [chain] = node.children.as_slice() {
            return self.is_constant_collection(chain) || self.name(node).is_some_and(|n| self.constants.contains(&n));
        }
        if let [chain, dot, member] = node.children.as_slice()
            && dot.kind == "'.'"
            && compact(member) == "keys"
        {
            return self.is_constant_collection(chain);
        }
        self.name(node).is_some_and(|n| self.constants.contains(&n))
    }

    fn collect(&mut self, node: &SyntaxNode, in_body: bool, found: &mut Collected) {
        match node.kind.as_str() {
            "function_name" => {
                self.declared.insert(text(node));
            }
            "identifier_pattern" | "variable_name" => {
                self.declared.insert(text(node));
                if !in_body {
                    *found.members.entry(text(node)).or_default() += 1;
                }
            }
            "constant_declaration" => self.constant(node, in_body, found),
            "pattern_initializer" => string_binding(node, &mut self.strings),
            "parameter" => parameter(node, &mut self.strings, found),
            kind if TYPE_DECLARATIONS.contains(&kind) => self.type_declaration(node, found),
            _ => {}
        }
        let in_body = in_body || node.kind == "code_block";
        node.children.iter().for_each(|c| self.collect(c, in_body, found));
    }

    fn constant(&mut self, node: &SyntaxNode, in_body: bool, found: &mut Collected) {
        let mut initialized = Vec::new();
        initializers(node, &mut initialized);
        for pattern in initialized {
            let value = child(pattern, "initializer").and_then(|i| child(i, "expression"));
            if value.is_some_and(literal_table) && value_typed(pattern) {
                let Some(start) = bound(pattern) else { continue };
                self.constants.insert(start);
                if !in_body {
                    found.shared.push((start, child(pattern, "pattern").map(compact).unwrap_or_default()));
                }
            }
        }
    }

    /// An enum of strings keeps the raw value its cases give, unless the file writes its own.
    fn type_declaration(&mut self, node: &SyntaxNode, found: &mut Collected) {
        let written = compact(node);
        let own = written.contains("varrawValue") || written.contains("letrawValue") || written.contains("init?(rawValue") || written.contains("init(rawValue");
        let name = node.children.iter().find(|c| matches!(c.kind.as_str(), "enum_name" | "type_identifier" | "struct_name" | "class_name"));
        let Some(name) = name.map(text) else { return };
        *found.own_values.entry(name.clone()).or_default() |= own;
        // the raw type is the first of the inherited ones, and `StringLike` is not `String`
        let raw = child(node, "type_inheritance_clause").map(compact).unwrap_or_default();
        let raw = raw.trim_start_matches(':').split(',').next().unwrap_or_default();
        if matches!(node.kind.as_str(), "raw_value_style_enum" | "union_style_enum")
            && matches!(raw, "String" | "Swift.String")
        {
            self.enums.insert(name);
        }
    }
}

/// The name that a chain of single-child expressions reads, if it is just a name.
pub(super) fn plain_name(node: &SyntaxNode) -> Option<&SyntaxNode> {
    let mut current = node;
    while current.kind != "declaration_identifier"
        && let [only] = current.children.as_slice()
    {
        current = only;
    }
    (current.kind == "declaration_identifier").then_some(current)
}

/// The pattern initializers of a declaration.
fn initializers<'a>(node: &'a SyntaxNode, found: &mut Vec<&'a SyntaxNode>) {
    for c in &node.children {
        match c.kind.as_str() {
            "pattern_initializer" => found.push(c),
            "pattern_initializer_list" => initializers(c, found),
            _ => {}
        }
    }
}

/// Whether the declared type, if any, is a value type of the language, which a `let` keeps as it is.
fn value_typed(pattern: &SyntaxNode) -> bool {
    let annotation = child(pattern, "pattern").and_then(|p| child(p, "type_annotation"));
    annotation.is_none_or(|annotation| {
        let written = compact(annotation);
        let type_ = written.trim_start_matches(':');
        type_.starts_with('[') || ["Set<", "Array<", "Dictionary<"].iter().any(|start| type_.starts_with(start))
    })
}

/// The start of the name a pattern initializer binds, when it binds one name.
pub(super) fn bound(node: &SyntaxNode) -> Option<usize> {
    let identifier = child(child(node, "pattern")?, "identifier_pattern")?;
    children(identifier, "declaration_identifier").next().map(|n| n.span.start_offset())
}

fn string_type(annotation: &SyntaxNode) -> bool {
    matches!(compact(annotation).trim_start_matches(':').trim_start_matches("inout"), "String" | "String?")
}

/// Whether the whole expression is `… ?? "text"`, which only a string is.
fn defaults_to_text(expression: &SyntaxNode) -> bool {
    let mut last = child(expression, "binary_expressions");
    while let Some(inner) = last.and_then(|node| child(node, "binary_expressions")) {
        last = Some(inner);
    }
    last.and_then(|node| node.children.iter().rfind(|c| c.kind == "binary_expression")).is_some_and(|part| {
        child(part, "binary_operator").is_some_and(|o| compact(o) == "??")
            && child(part, "prefix_expression").and_then(literal_text).is_some_and(|text| text.starts_with('"'))
    })
}

/// Whether an expression is an array or dictionary literal whose elements are all literals.
fn literal_table(node: &SyntaxNode) -> bool {
    match node.kind.as_str() {
        "array_literal" | "dictionary_literal" => elements(node).iter().all(|e| is_literal(e)),
        _ => matches!(node.children.as_slice(), [only] if literal_table(only)),
    }
}

/// The expressions of an array or dictionary literal.
fn elements(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    for c in &node.children {
        if c.kind == "expression" {
            found.push(c);
        } else {
            found.extend(elements(c));
        }
    }
    found
}

/// `let name: String`, or `let name = … ?? "text"`.
fn string_binding(node: &SyntaxNode, strings: &mut HashSet<usize>) {
    let annotated = child(node, "pattern").and_then(|p| child(p, "type_annotation")).is_some_and(string_type);
    let defaulted = child(node, "initializer").and_then(|i| child(i, "expression")).is_some_and(defaults_to_text);
    if annotated || defaulted {
        strings.extend(bound(node));
    }
}

fn parameter(node: &SyntaxNode, strings: &mut HashSet<usize>, found: &mut Collected) {
    let name = child(node, "local_parameter_name").or_else(|| child(node, "external_parameter_name"));
    let Some(start) = name.map(|n| n.span.start_offset()) else { return };
    let Some(annotation) = child(node, "type_annotation") else { return };
    if child(annotation, "'inout'").is_none() {
        found.parameters.insert(start);
    }
    if string_type(annotation) {
        strings.insert(start);
    }
}
