//! The functions that a project uses as values: a name that is read, not called, such as an
//! argument, an assigned or returned value or an element of a collection. The type of such a
//! function is fixed by the place that takes it. A reference is resolved as far as the syntax says
//! whose function it names, so that a function of the same name in another type is not covered.
use super::inheritance::{Supertypes, lineage, members, type_declarations, type_name};
use super::trees::{child, children, compact, descendants, token};
use std::collections::{BTreeMap, HashMap, HashSet};
use ward_analysis_api::domain::ir::SyntaxNode;

/// The nodes that open a scope for local names.
const SCOPES: [&str; 8] = [
    "function_declaration",
    "initializer_declaration",
    "subscript_declaration",
    "closure_expression",
    "code_block",
    "switch_case",
    "if_statement",
    "for_in_statement",
];

/// What the declarations of the project say about names.
struct Declared<'a> {
    supertypes: &'a Supertypes,
    types: HashSet<String>,
    /// The property names of each type, without the inherited ones.
    properties: HashMap<String, HashSet<String>>,
}

/// The references to a name, by what they can say about the function. A name is written `name`,
/// or `name(label:)` when the reference gives the labels.
#[derive(Default)]
pub struct ValueUses {
    /// `self.name`, `Type.name` and a bare name in a type: the function of a type or of one it inherits.
    typed: HashSet<(String, String)>,
    /// A bare name: a global or local function.
    bare: HashSet<String>,
    /// `value.name`, whose receiver has no known type.
    member: HashSet<String>,
    /// The names of every property of the project, which `value.name` more likely reads.
    properties: HashSet<String>,
}

impl ValueUses {
    /// Reads every tree once.
    #[must_use]
    pub fn collect(trees: &BTreeMap<String, SyntaxNode>, supertypes: &Supertypes) -> Self {
        let declared = declared(trees, supertypes);
        let mut uses = Self { properties: declared.properties.values().flatten().cloned().collect(), ..Self::default() };
        let mut walk = Walk { declared: &declared, uses: &mut uses, type_: None, locals: vec![HashSet::new()] };
        trees.values().for_each(|tree| walk.visit(tree, false));
        uses
    }

    /// Whether the function `name`, with the key `key`, of `type_` is used as a value.
    #[must_use]
    pub fn contains(&self, type_: Option<&str>, name: &str, key: &str) -> bool {
        [name, key].into_iter().any(|written| match type_ {
            Some(type_) => {
                self.typed.contains(&(type_.to_owned(), written.to_owned()))
                    || (self.member.contains(written) && !self.properties.contains(name))
            }
            None => self.bare.contains(written),
        })
    }
}

fn declared<'a>(trees: &BTreeMap<String, SyntaxNode>, supertypes: &'a Supertypes) -> Declared<'a> {
    let mut declared = Declared { supertypes, types: HashSet::new(), properties: HashMap::new() };
    for declaration in trees.values().flat_map(type_declarations) {
        let Some(name) = type_name(declaration) else {
            continue;
        };
        let kinds = ["variable_declaration", "constant_declaration", "protocol_property_declaration"];
        let properties = members(declaration, &kinds).into_iter().flat_map(property_names);
        declared.properties.entry(name.clone()).or_default().extend(properties);
        declared.types.insert(name);
    }
    declared
}

fn property_names(declaration: &SyntaxNode) -> Vec<String> {
    if let Some(name) = child(declaration, "variable_name") {
        return vec![compact(name)];
    }
    descendants(declaration, "pattern_initializer")
        .into_iter()
        .filter_map(|initializer| child(initializer, "pattern"))
        .flat_map(|pattern| descendants(pattern, "identifier_pattern"))
        .map(compact)
        .collect()
}

/// The arguments of an attribute, such as `completion: .custom(name)` of a property wrapper, which
/// the grammar keeps as a list of tokens.
fn token_uses(walk: &mut Walk<'_>, list: &SyntaxNode) {
    let parts: Vec<&SyntaxNode> = list.children.iter().filter_map(|c| c.children.first()).collect();
    for (at, part) in parts.iter().enumerate() {
        if part.kind != "label_identifier" || is_label_or_callee(list.children.get(at + 1)) {
            continue;
        }
        let name = compact(part);
        match (at.checked_sub(1).map(|i| compact(parts[i])), at.checked_sub(2).map(|i| parts[i])) {
            (Some(dot), Some(receiver)) if dot == "." && receiver.kind == "label_identifier" => walk.member(receiver, &name),
            (Some(dot), _) if dot == "." => {}
            _ if !walk.is_variable(&name) => walk.bare(&name),
            _ => {}
        }
    }
    list.children.iter().for_each(|child| walk.visit(child, false));
}

/// Whether the token after a name makes it a label, `name:`, or a call, `name(`.
fn is_label_or_callee(next: Option<&SyntaxNode>) -> bool {
    next.is_some_and(|next| matches!(compact(next).chars().next(), Some(':' | '(')))
}

struct Walk<'a> {
    declared: &'a Declared<'a>,
    uses: &'a mut ValueUses,
    type_: Option<String>,
    locals: Vec<HashSet<String>>,
}

impl Walk<'_> {
    /// Visits `node`; `callee` says that it names what a call calls, which is no use as a value.
    fn visit(&mut self, node: &SyntaxNode, callee: bool) {
        if let Some(name) = type_name(node) {
            let outer = self.type_.replace(name);
            self.scope(node);
            self.type_ = outer;
            return;
        }
        match node.kind.as_str() {
            kind if SCOPES.contains(&kind) => self.scope(node),
            "postfix_expression" => self.postfix(node, callee),
            "primary_expression" => self.primary(node, callee),
            "balanced_tokens" => token_uses(self, node),
            _ => {
                self.bind(node);
                node.children.iter().for_each(|child| self.visit(child, false));
            }
        }
    }

    fn scope(&mut self, node: &SyntaxNode) {
        self.locals.push(HashSet::new());
        node.children.iter().for_each(|child| self.visit(child, false));
        self.locals.pop();
    }

    /// Records the local names that `node` declares.
    fn bind(&mut self, node: &SyntaxNode) {
        let names: Vec<String> = match node.kind.as_str() {
            "identifier_pattern" | "closure_parameter_name" => vec![compact(node)],
            "closure_parameter_clause_identifier_list" => children(node, "declaration_identifier").map(compact).collect(),
            "parameter" => child(node, "local_parameter_name")
                .or_else(|| child(node, "external_parameter_name"))
                .map(compact)
                .into_iter()
                .collect(),
            _ => return,
        };
        if let Some(frame) = self.locals.last_mut() {
            frame.extend(names);
        }
    }

    fn postfix(&mut self, node: &SyntaxNode, callee: bool) {
        let Some(base) = node.children.first() else {
            return;
        };
        let rest = &node.children[1..];
        let called = rest.iter().any(|c| c.kind == "function_call_argument_clause" || c.kind.starts_with("trailing_closure"));
        if let Some(labels) = child(node, "argument_names") {
            self.labelled(base, labels);
        } else if let Some(name) = child(node, "declaration_identifier").filter(|_| rest.iter().any(|c| token(c) == Some("."))) {
            if !callee {
                self.member(base, &compact(name));
            }
            self.visit(base, false);
        } else {
            // A wrapper, `f?` or `f<T>` names the same callee as what it wraps.
            let wraps = rest.iter().all(|c| c.kind == "postfix_operator");
            self.visit(base, called || (callee && wraps));
            rest.iter().for_each(|child| self.visit(child, false));
        }
    }

    /// `name(label:)` or `receiver.name(label:)`.
    fn labelled(&mut self, reference: &SyntaxNode, labels: &SyntaxNode) {
        let labels: String = children(labels, "argument_name").map(compact).collect();
        let parts = &reference.children;
        let named = child(reference, "declaration_identifier");
        match (parts.first(), named) {
            (Some(base), Some(name)) if parts.len() > 1 => {
                self.member(base, &format!("{}({labels})", compact(name)));
                self.visit(base, false);
            }
            _ => self.bare(&format!("{}({labels})", compact(reference))),
        }
    }

    fn primary(&mut self, node: &SyntaxNode, callee: bool) {
        match child(node, "declaration_identifier") {
            Some(name) if !callee => {
                let name = compact(name);
                if !self.is_variable(&name) {
                    self.bare(&name);
                }
            }
            _ => node.children.iter().for_each(|child| self.visit(child, false)),
        }
    }

    /// Whether a bare `name` reads a local, a parameter or a property of the enclosing type.
    fn is_variable(&self, name: &str) -> bool {
        self.locals.iter().any(|frame| frame.contains(name))
            || self.type_.as_deref().is_some_and(|type_| {
                lineage(type_, self.declared.supertypes)
                    .iter()
                    .any(|owner| self.declared.properties.get(owner).is_some_and(|names| names.contains(name)))
            })
    }

    fn bare(&mut self, written: &str) {
        self.uses.bare.insert(written.to_owned());
        if let Some(type_) = self.type_.clone() {
            self.typed(&type_, written);
        }
    }

    fn member(&mut self, receiver: &SyntaxNode, written: &str) {
        let receiver = compact(receiver);
        let owner = match receiver.as_str() {
            "self" | "Self" => self.type_.clone(),
            _ => receiver
                .split('<')
                .next()
                .and_then(|path| path.rsplit('.').next())
                .filter(|name| self.declared.types.contains(*name))
                .map(str::to_owned),
        };
        match owner {
            Some(owner) => self.typed(&owner, written),
            None => {
                self.uses.member.insert(written.to_owned());
            }
        }
    }

    fn typed(&mut self, type_: &str, written: &str) {
        for owner in lineage(type_, self.declared.supertypes) {
            self.uses.typed.insert((owner, written.to_owned()));
        }
    }
}
