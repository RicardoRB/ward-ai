//! The callers of a flag parameter in other files (`flag-parameter-only-selects-branch`). A call in
//! another file counts only when its receiver is known to be the declaring type:
//! - `T.M(..)` for a static method;
//! - `x.M(..)` and `this.x.M(..)` where every declaration of `x` in the calling member, else in its
//!   type, says `T` (or `var x = new T(..)`);
//! - `new T(..).M(..)`, and `M(..)` inside another part of `T`.
//!
//! `T` must be one type of the project (or the parts of one), declare `M` once, and be visible from
//! the calling file by its namespace. Anything else reports nothing.

use super::smells::{Candidate, FileFlags, LiteralArgument, file_flags, passes_literal};
use super::syntax::{child, children, name_text, sole_descendant, text};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::ProjectCheck;
use ward_analysis_engine::domain::rule::ProjectMatch;

const TYPES: [&str; 6] = ["class_declaration", "struct_declaration", "record_declaration", "interface_declaration", "enum_declaration", "delegate_declaration"];
/// The nodes that declare a type with their modifiers.
const DECLARERS: [&str; 2] = ["type_declaration", "member_declaration"];

/// The flag parameters of the project: those a call of their own file or of another file flags.
pub struct FlagParameterCheck {
    message: String,
}

impl FlagParameterCheck {
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

impl ProjectCheck for FlagParameterCheck {
    fn project(&self, trees: &BTreeMap<String, SyntaxNode>) -> Vec<ProjectMatch> {
        let files: BTreeMap<&str, File<'_>> = trees.iter().map(|(path, root)| (path.as_str(), File::read(root))).collect();
        let index = Index::of(&files);
        let mut found = Vec::new();
        for (path, file) in &files {
            for candidate in &file.flags.candidates {
                if file.flags.flags_itself(candidate) || index.called_elsewhere(path, candidate) {
                    found.push(ProjectMatch { path: (*path).to_owned(), span: Some(candidate.node.span), message: self.message.clone() });
                }
            }
        }
        log::debug!("rule=flag-parameter-only-selects-branch files={} reported={}", files.len(), found.len());
        found
    }
}

struct Method {
    name: String,
    is_static: bool,
    start: usize,
    end: usize,
}

/// One declaration of a type.
struct Type {
    name: String,
    namespace: String,
    partial: bool,
    methods: Vec<Method>,
}

struct File<'t> {
    flags: FileFlags<'t>,
    types: Vec<Type>,
    /// The namespaces whose types the file sees: its own and those it imports.
    namespace: String,
    usings: BTreeSet<String>,
    global_usings: BTreeSet<String>,
    /// The names a `using N = ..;` of the file gives another meaning, and its local functions.
    shadowed: BTreeSet<String>,
}

impl<'t> File<'t> {
    fn read(root: &'t SyntaxNode) -> Self {
        let mut file = Self { flags: file_flags(root), types: Vec::new(), namespace: String::new(), usings: BTreeSet::new(), global_usings: BTreeSet::new(), shadowed: BTreeSet::new() };
        file.visit(root, "", false);
        file
    }

    fn visit(&mut self, node: &SyntaxNode, namespace: &str, partial: bool) {
        let mut namespace = namespace.to_owned();
        match node.kind.as_str() {
            "namespace_declaration" => {
                let own = child(node, "qualified_identifier").map(text).unwrap_or_default();
                namespace = if namespace.is_empty() { own } else { format!("{namespace}.{own}") };
                self.namespace.clone_from(&namespace);
            }
            "using_directive" => self.using(node),
            "local_function_declaration" => {
                self.shadowed.insert(child(node, "member_name").or_else(|| child(node, "identifier")).map(text).unwrap_or_default());
            }
            kind if TYPES.contains(&kind) => self.types.push(declared_type(node, &namespace, partial)),
            _ => {}
        }
        let partial = if DECLARERS.contains(&node.kind.as_str()) { children(node, "modifier").any(|m| text(m) == "partial") } else { partial };
        for part in &node.children {
            // A file-scoped namespace is the sibling before the types it holds.
            if let Some(scoped) = sole_descendant(part, "file_scoped_namespace_declaration") {
                namespace = child(scoped, "qualified_identifier").map(text).unwrap_or_default();
                self.namespace.clone_from(&namespace);
            }
            self.visit(part, &namespace, partial);
        }
    }

    fn using(&mut self, node: &SyntaxNode) {
        let written = text(node);
        let target = written.trim_end_matches(';');
        if let Some((alias, _)) = target.split_once('=') {
            let alias = alias.trim_start_matches("global").trim_start_matches("using");
            self.shadowed.insert(alias.to_owned());
        } else if let Some(all) = target.strip_prefix("globalusing") {
            self.global_usings.insert(all.to_owned());
        } else if let Some(own) = target.strip_prefix("using") {
            self.usings.insert(own.to_owned());
        }
    }

    fn sees(&self, namespace: &str, global: &BTreeSet<&str>) -> bool {
        namespace.is_empty()
            || self.namespace == namespace
            || self.namespace.strip_prefix(namespace).is_some_and(|rest| rest.starts_with('.'))
            || self.usings.contains(namespace)
            || global.contains(namespace)
    }
}

fn declared_type(node: &SyntaxNode, namespace: &str, partial: bool) -> Type {
    let body = child(node, "class_body").or_else(|| child(node, "struct_body")).or_else(|| child(node, "interface_body"));
    let methods = body.into_iter().flat_map(|body| children(body, "member_declaration")).filter_map(|member| {
        let method = child(member, "member_body").and_then(|b| child(b, "method_declaration"))?;
        Some(Method {
            name: child(method, "member_name").map(text)?,
            is_static: children(member, "modifier").any(|m| text(m) == "static"),
            start: method.span.start_offset(),
            end: method.span.end_offset(),
        })
    });
    Type { name: name_text(node), namespace: namespace.to_owned(), partial, methods: methods.collect() }
}

/// The types of the project by name, and every literal call by method name with its file.
struct Index<'a, 't> {
    types: HashMap<&'a str, Vec<(&'a str, &'a Type)>>,
    calls: HashMap<&'a str, Vec<(&'a str, &'a File<'t>, &'a LiteralArgument<'t>)>>,
    global_usings: BTreeSet<&'a str>,
}

impl<'a, 't> Index<'a, 't> {
    fn of(files: &'a BTreeMap<&'a str, File<'t>>) -> Self {
        let mut index = Self { types: HashMap::new(), calls: HashMap::new(), global_usings: BTreeSet::new() };
        for (path, file) in files {
            for declared in &file.types {
                index.types.entry(&declared.name).or_default().push((path, declared));
            }
            for call in &file.flags.calls {
                index.calls.entry(&call.method).or_default().push((path, file, call));
            }
            index.global_usings.extend(file.global_usings.iter().map(String::as_str));
        }
        index
    }

    fn called_elsewhere(&self, path: &str, candidate: &Candidate<'_>) -> bool {
        let Some((owner, is_static)) = self.owner(path, candidate) else { return false };
        self.calls.get(candidate.method.as_str()).into_iter().flatten().any(|(from, file, call)| {
            *from != path && passes_literal(call, candidate) && file.sees(&owner.namespace, &self.global_usings) && !file.shadowed.contains(&owner.name) && !file.shadowed.contains(&call.method) && receives(call, &owner.name, is_static)
        })
    }

    /// The type that declares the method of `candidate`, when the project has one such type (whole
    /// or in parts) and it declares the method once.
    fn owner(&self, path: &str, candidate: &Candidate<'_>) -> Option<(&'a Type, bool)> {
        let at = candidate.node.span.start_offset();
        let holds = |method: &&Method| method.name == candidate.method && method.start <= at && at < method.end;
        let (owner, method) = self.types.values().flatten().filter(|(own, _)| *own == path).find_map(|(_, declared)| declared.methods.iter().find(holds).map(|method| (*declared, method)))?;
        let parts = self.types.get(owner.name.as_str())?;
        let one_type = parts.len() == 1 || parts.iter().all(|(_, part)| part.partial && part.namespace == owner.namespace);
        let once = parts.iter().flat_map(|(_, part)| &part.methods).filter(|m| m.name == candidate.method).count() == 1;
        (one_type && once).then_some((owner, method.is_static))
    }
}

/// Whether the receiver of `call` is known to be `owner`.
fn receives(call: &LiteralArgument<'_>, owner: &str, is_static: bool) -> bool {
    let Some((node, above)) = call.path.split_last() else { return false };
    let Some(callee) = node.children.first() else { return false };
    let [receiver, dot, ..] = callee.children.as_slice() else {
        return enclosing(above, &TYPES).is_some_and(|own| name_text(own) == owner);
    };
    if dot.kind != "'.'" {
        // `M(..)` whose callee is a name with type arguments has no receiver either.
        return false;
    }
    let receiver = receiver.children.first().filter(|_| receiver.children.len() == 1).unwrap_or(receiver);
    match receiver.kind.as_str() {
        "object_creation_expression" => !is_static && created(receiver) == Some(owner.to_owned()),
        "simple_name" if is_static => text(receiver) == owner,
        "simple_name" => declared_as(above, &text(receiver), owner, true),
        _ => !is_static && this_field(receiver).is_some_and(|field| declared_as(above, &field, owner, false)),
    }
}

/// The `x` of a receiver written `this.x`.
fn this_field(receiver: &SyntaxNode) -> Option<String> {
    let [this, _, field] = receiver.children.as_slice() else { return None };
    (text(this) == "this" && field.kind == "identifier").then(|| text(field))
}

fn enclosing<'t>(path: &[&'t SyntaxNode], kinds: &[&str]) -> Option<&'t SyntaxNode> {
    path.iter().rev().find(|node| kinds.contains(&node.kind.as_str())).copied()
}

/// The type a written type or a creation names, without `?` and type arguments.
fn type_name(written: &SyntaxNode) -> String {
    let written = text(written);
    let bare = written.split('<').next().unwrap_or_default();
    bare.trim_end_matches('?').to_owned()
}

fn created(creation: &SyntaxNode) -> Option<String> {
    child(creation, "type_").map(type_name)
}

/// Whether every declaration of `name` that the call can see says `owner`: those of the calling
/// member when `locals` and it has some, else the fields and properties of its type.
fn declared_as(above: &[&SyntaxNode], name: &str, owner: &str, locals: bool) -> bool {
    let mut found = Vec::new();
    if let Some(member) = enclosing(above, &["member_declaration"]).filter(|_| locals) {
        bindings(member, name, &mut Vec::new(), &mut found);
    }
    if found.is_empty() {
        let body = enclosing(above, &TYPES).and_then(|own| child(own, "class_body").or_else(|| child(own, "struct_body")));
        for member in body.into_iter().flat_map(|body| children(body, "member_declaration")) {
            let data = child(member, "member_body").and_then(|b| child(b, "field_declaration").or_else(|| child(b, "property_declaration")));
            if let Some(data) = data {
                bindings(data, name, &mut vec![member], &mut found);
            }
        }
    }
    !found.is_empty() && found.iter().all(|declared| declared.as_deref() == Some(owner))
}

/// The type of each place below `node` that gives `name` a meaning, none where it cannot be told. A
/// place is any identifier that is not a plain use, a member name or an argument label.
fn bindings<'t>(node: &'t SyntaxNode, name: &str, path: &mut Vec<&'t SyntaxNode>, found: &mut Vec<Option<String>>) {
    if node.kind == "identifier" {
        let uses = ["simple_name", "primary_expression", "argument_name", "initializer_target"];
        if text(node) == name && path.last().is_some_and(|parent| !uses.contains(&parent.kind.as_str())) {
            found.push(binding_type(path));
        }
        return;
    }
    path.push(node);
    node.children.iter().for_each(|part| bindings(part, name, path, found));
    path.pop();
}

/// The type the declaration above an identifier writes; `path` ends with its parent.
fn binding_type(path: &[&SyntaxNode]) -> Option<String> {
    let parent = path.last()?;
    match parent.kind.as_str() {
        "parameter" => child(parent, "type_").map(type_name),
        "local_variable_declarator" => {
            let declaration = enclosing(path, &["local_variable_declaration"])?;
            let written = child(declaration, "local_variable_type")?;
            child(written, "type_").map(type_name).or_else(|| {
                let value = child(parent, "local_variable_initializer")?;
                (text(written) == "var").then(|| sole_descendant(value, "object_creation_expression").and_then(created))?
            })
        }
        "variable_declarator" => enclosing(path, &["field_declaration"]).and_then(|field| child(field, "type_")).map(type_name),
        "member_name" => enclosing(path, &["property_declaration"]).and_then(|property| child(property, "type_")).map(type_name),
        _ => None,
    }
}
