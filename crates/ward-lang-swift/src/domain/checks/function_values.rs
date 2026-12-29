//! The functions that a project uses as values: a name that is read, not called, such as an
//! argument, an assigned or returned value or an element of a collection. The type of such a
//! function is fixed by the place that takes it. A reference is resolved as far as the syntax says
//! whose function it names, so that a function of the same name in another type is not covered.
use super::inheritance::{Supertypes, lineage, members, type_declarations, type_name};
use super::trees::{child, children, compact, descendants, token};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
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

/// A bare name read in a file.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
struct BareUse {
    /// `name`, or `name(label:)` when the reference gives the labels.
    written: String,
    /// The type it is read in.
    type_: Option<String>,
    /// Whether it is no use of a function when it reads a name of an earlier file or a property of
    /// its type, which only the project shows.
    may_be_variable: bool,
}

/// A `receiver.name` read in a file.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
struct MemberUse {
    written: String,
    /// The type the receiver names, or the enclosing one for `self`.
    owner: Option<String>,
    /// Whether `owner` is the enclosing type; else it counts only when the project declares it.
    of_self: bool,
}

/// What one file says about the names of functions read as values.
#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileUses {
    /// The property names of each type that the file declares, without the inherited ones.
    types: BTreeMap<String, BTreeSet<String>>,
    /// The names that the file declares outside every scope, which hide the bare names of the
    /// files after it.
    outer: BTreeSet<String>,
    bare: BTreeSet<BareUse>,
    members: BTreeSet<MemberUse>,
}

impl FileUses {
    /// Reads the tree of one file.
    #[must_use]
    pub fn read(root: &SyntaxNode) -> Self {
        let mut walk = Walk { uses: Self { types: declared_types(root), ..Self::default() }, type_: None, locals: vec![HashSet::new()] };
        walk.visit(root, false);
        let mut uses = walk.uses;
        uses.outer = walk.locals.into_iter().flatten().collect();
        uses
    }
}

/// The references to a name, by what they can say about the function.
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

/// What the declarations of the project say about names.
struct Declared<'a> {
    supertypes: &'a Supertypes,
    /// The property names of each type, without the inherited ones.
    properties: HashMap<&'a str, HashSet<&'a str>>,
}

impl Declared<'_> {
    /// Whether a property of `type_` or of a type it inherits is called `name`.
    fn has_property(&self, type_: &str, name: &str) -> bool {
        lineage(type_, self.supertypes).iter().any(|owner| self.properties.get(owner.as_str()).is_some_and(|names| names.contains(name)))
    }
}

impl ValueUses {
    /// Joins the uses of the files, given in path order, keeping those of the `wanted` names.
    pub fn join<'a>(files: impl Iterator<Item = &'a FileUses> + Clone, supertypes: &'a Supertypes, wanted: &HashSet<&str>) -> Self {
        let mut declared = Declared { supertypes, properties: HashMap::new() };
        for (name, properties) in files.clone().flat_map(|file| &file.types) {
            declared.properties.entry(name).or_default().extend(properties.iter().map(String::as_str));
        }
        let properties = declared.properties.values().flatten().map(|name| (*name).to_owned()).collect();
        let mut uses = Self { properties, ..Self::default() };
        let mut earlier: HashSet<&str> = HashSet::new();
        for file in files {
            for bare in file.bare.iter().filter(|bare| wanted.contains(bare.written.as_str())) {
                uses.add_bare(bare, &earlier, &declared);
            }
            for member in file.members.iter().filter(|member| wanted.contains(member.written.as_str())) {
                uses.add_member(member, &declared);
            }
            earlier.extend(file.outer.iter().map(String::as_str));
        }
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

    fn add_bare(&mut self, bare: &BareUse, earlier: &HashSet<&str>, declared: &Declared<'_>) {
        let written = bare.written.as_str();
        let is_variable = earlier.contains(written) || bare.type_.as_deref().is_some_and(|type_| declared.has_property(type_, written));
        if bare.may_be_variable && is_variable {
            return;
        }
        self.bare.insert(written.to_owned());
        if let Some(type_) = &bare.type_ {
            self.typed(type_, written, declared);
        }
    }

    fn add_member(&mut self, member: &MemberUse, declared: &Declared<'_>) {
        let owner = member.owner.as_deref().filter(|owner| member.of_self || declared.properties.contains_key(owner));
        match owner {
            Some(owner) => self.typed(owner, &member.written, declared),
            None => {
                self.member.insert(member.written.clone());
            }
        }
    }

    fn typed(&mut self, type_: &str, written: &str, declared: &Declared<'_>) {
        for owner in lineage(type_, declared.supertypes) {
            self.typed.insert((owner, written.to_owned()));
        }
    }
}

/// The types that the file declares or extends, each with its property names.
fn declared_types(root: &SyntaxNode) -> BTreeMap<String, BTreeSet<String>> {
    let mut types: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for declaration in type_declarations(root) {
        let Some(name) = type_name(declaration) else {
            continue;
        };
        let kinds = ["variable_declaration", "constant_declaration", "protocol_property_declaration"];
        let properties = members(declaration, &kinds).into_iter().flat_map(property_names);
        types.entry(name).or_default().extend(properties);
    }
    types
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
fn token_uses(walk: &mut Walk, list: &SyntaxNode) {
    let parts: Vec<&SyntaxNode> = list.children.iter().filter_map(|c| c.children.first()).collect();
    for (at, part) in parts.iter().enumerate() {
        if part.kind != "label_identifier" || is_label_or_callee(list.children.get(at + 1)) {
            continue;
        }
        let name = compact(part);
        match (at.checked_sub(1).map(|i| compact(parts[i])), at.checked_sub(2).map(|i| parts[i])) {
            (Some(dot), Some(receiver)) if dot == "." && receiver.kind == "label_identifier" => walk.member(receiver, &name),
            (Some(dot), _) if dot == "." => {}
            _ if !walk.is_local(&name) => walk.bare(&name, true),
            _ => {}
        }
    }
    list.children.iter().for_each(|child| walk.visit(child, false));
}

/// Whether the token after a name makes it a label, `name:`, or a call, `name(`.
fn is_label_or_callee(next: Option<&SyntaxNode>) -> bool {
    next.is_some_and(|next| matches!(compact(next).chars().next(), Some(':' | '(')))
}

struct Walk {
    uses: FileUses,
    type_: Option<String>,
    locals: Vec<HashSet<String>>,
}

impl Walk {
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
            _ => self.bare(&format!("{}({labels})", compact(reference)), false),
        }
    }

    fn primary(&mut self, node: &SyntaxNode, callee: bool) {
        match child(node, "declaration_identifier") {
            Some(name) if !callee => {
                let name = compact(name);
                if !self.is_local(&name) {
                    self.bare(&name, true);
                }
            }
            _ => node.children.iter().for_each(|child| self.visit(child, false)),
        }
    }

    /// Whether a bare `name` reads a local or a parameter that the file has declared so far.
    fn is_local(&self, name: &str) -> bool {
        self.locals.iter().any(|frame| frame.contains(name))
    }

    fn bare(&mut self, written: &str, may_be_variable: bool) {
        self.uses.bare.insert(BareUse { written: written.to_owned(), type_: self.type_.clone(), may_be_variable });
    }

    fn member(&mut self, receiver: &SyntaxNode, written: &str) {
        let receiver = compact(receiver);
        let of_self = matches!(receiver.as_str(), "self" | "Self");
        let owner = if of_self {
            self.type_.clone()
        } else {
            receiver.split('<').next().and_then(|path| path.rsplit('.').next()).map(str::to_owned)
        };
        self.uses.members.insert(MemberUse { written: written.to_owned(), owner, of_self });
    }
}
