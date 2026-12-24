//! The callers of a flag parameter (`flag-parameter-only-selects-branch`) that a name alone does
//! not settle. A call counts when its receiver is known to be the declaring type:
//! - `T.M(..)` for a static method, also written with its namespace, or `M(..)` under
//!   `using static`;
//! - `x.M(..)`, `x?.M(..)` and `this.x.M(..)` where every declaration of `x` in the calling member,
//!   else in its type, says `T` (or `var x = new T(..)`);
//! - `new T(..).M(..)`, and `M(..)` inside another part of `T`;
//! - for a constructor, `new T(..)`, `T x = new(..)`, `: this(..)` and `: base(..)`.
//!
//! `T` must be the one type its name means where the call is, and no other overload of it may take
//! the call. Anything else reports nothing.

use super::smells::{Candidate, FileFlags, LiteralArgument, Parameter, callable, file_flags, parameters, reaches, takes};
use super::syntax::{child, children, name_text, sole_descendant, text};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::ProjectCheck;
use ward_analysis_engine::domain::rule::ProjectMatch;

const TYPES: [&str; 7] = ["union_declaration", "class_declaration", "struct_declaration", "record_declaration", "interface_declaration", "enum_declaration", "delegate_declaration"];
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
                if file.flags.flags_itself(candidate) || index.called(path, candidate) {
                    found.push(ProjectMatch { path: (*path).to_owned(), span: Some(candidate.node.span), message: self.message.clone() });
                }
            }
        }
        log::debug!("rule=flag-parameter-only-selects-branch files={} reported={}", files.len(), found.len());
        found
    }
}

/// A method or a constructor of a type.
struct Method {
    name: String,
    constructor: bool,
    is_static: bool,
    start: usize,
    end: usize,
    parameters: Vec<Parameter>,
}

/// One declaration of a type.
struct Type {
    name: String,
    namespace: String,
    partial: bool,
    bases: Vec<String>,
    methods: Vec<Method>,
}

struct File<'t> {
    flags: FileFlags<'t>,
    types: Vec<Type>,
    /// The namespaces whose types the file sees: its own and those it imports.
    namespace: String,
    usings: BTreeSet<String>,
    global_usings: BTreeSet<String>,
    /// The types `using static` and `global using static` name.
    statics: BTreeSet<String>,
    global_statics: BTreeSet<String>,
    /// The names a `using N = ..;` of the file gives another meaning, and its local functions.
    shadowed: BTreeSet<String>,
}

impl<'t> File<'t> {
    fn read(root: &'t SyntaxNode) -> Self {
        let mut file = Self { flags: file_flags(root), types: Vec::new(), namespace: String::new(), usings: BTreeSet::new(), global_usings: BTreeSet::new(), statics: BTreeSet::new(), global_statics: BTreeSet::new(), shadowed: BTreeSet::new() };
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
        let (global, target) = target.strip_prefix("global").map_or((false, target), |rest| (true, rest));
        let target = target.strip_prefix("using").unwrap_or(target);
        if let Some((alias, _)) = target.split_once('=') {
            self.shadowed.insert(alias.to_owned());
        } else if let Some(imported) = node.children.iter().any(|c| text(c) == "static").then(|| target.strip_prefix("static")).flatten() {
            let set = if global { &mut self.global_statics } else { &mut self.statics };
            set.insert(imported.to_owned());
        } else {
            let set = if global { &mut self.global_usings } else { &mut self.usings };
            set.insert(target.to_owned());
        }
    }

    /// The namespace of the code under `above`: the namespace blocks around it, else the
    /// file-scoped one.
    fn namespace_at(&self, above: &[&SyntaxNode]) -> String {
        let blocks = above.iter().filter(|node| node.kind == "namespace_declaration").filter_map(|node| child(node, "qualified_identifier").map(text));
        let written = blocks.fold(String::new(), |outer, inner| join(&outer, &inner));
        if written.is_empty() { self.namespace.clone() } else { written }
    }
}

/// Where a call is written.
struct Site<'f, 't> {
    file: &'f File<'t>,
    namespace: String,
}

impl Site<'_, '_> {
    /// The namespaces the call is inside, innermost first, the global one last.
    fn enclosing_namespaces(&self) -> impl Iterator<Item = &str> {
        std::iter::successors(Some(self.namespace.as_str()), |inner| (!inner.is_empty()).then(|| inner.rsplit_once('.').map_or("", |(outer, _)| outer)))
    }
}

fn declared_type(node: &SyntaxNode, namespace: &str, partial: bool) -> Type {
    let body = child(node, "class_body").or_else(|| child(node, "struct_body")).or_else(|| child(node, "interface_body"));
    let methods = body.into_iter().flat_map(|body| children(body, "member_declaration")).filter_map(declared_method);
    let bases = child(node, "class_base").into_iter().flat_map(|list| children(list, "base_type")).map(base_name);
    Type { name: name_text(node), namespace: namespace.to_owned(), partial, bases: bases.collect(), methods: methods.collect() }
}

fn declared_method(member: &SyntaxNode) -> Option<Method> {
    let (method, constructor) = callable(member)?;
    Some(Method {
        name: if constructor { name_text(method) } else { child(method, "member_name").map(text)? },
        constructor,
        is_static: children(member, "modifier").any(|m| text(m) == "static"),
        start: method.span.start_offset(),
        end: method.span.end_offset(),
        parameters: child(method, "parameter_list").map(parameters).unwrap_or_default(),
    })
}

/// The types of the project by name, and every literal call by what it calls with its file.
struct Index<'a, 't> {
    types: HashMap<&'a str, Vec<(&'a str, &'a Type)>>,
    calls: HashMap<&'a str, Vec<(&'a File<'t>, &'a LiteralArgument<'t>)>>,
    constructions: Vec<(&'a File<'t>, &'a LiteralArgument<'t>)>,
    global_usings: BTreeSet<&'a str>,
    global_statics: BTreeSet<&'a str>,
}

/// The method of a candidate and the type that declares it.
struct Owner<'a> {
    declared: &'a Type,
    method: &'a Method,
}

impl<'a, 't> Index<'a, 't> {
    fn of(files: &'a BTreeMap<&'a str, File<'t>>) -> Self {
        let mut index = Self { types: HashMap::new(), calls: HashMap::new(), constructions: Vec::new(), global_usings: BTreeSet::new(), global_statics: BTreeSet::new() };
        for (path, file) in files {
            for declared in &file.types {
                index.types.entry(&declared.name).or_default().push((path, declared));
            }
            for call in &file.flags.calls {
                if call.constructor {
                    index.constructions.push((file, call));
                } else {
                    index.calls.entry(&call.method).or_default().push((file, call));
                }
            }
            index.global_usings.extend(file.global_usings.iter().map(String::as_str));
            index.global_statics.extend(file.global_statics.iter().map(String::as_str));
        }
        index
    }

    fn called(&self, path: &str, candidate: &Candidate<'_>) -> bool {
        let Some(owner) = self.owner(path, candidate) else { return false };
        let calls = if candidate.constructor { Some(&self.constructions) } else { self.calls.get(candidate.method.as_str()) };
        calls.into_iter().flatten().any(|&(file, call)| {
            if !reaches(call, candidate) || !self.binds(&owner, call) {
                return false;
            }
            let site = Site { file, namespace: file.namespace_at(&call.path) };
            if candidate.constructor { self.constructs(&site, call, owner.declared) } else { self.receives(&site, call, &owner) }
        })
    }

    /// The type that declares the method of `candidate`, when the project has one such type, whole
    /// or in parts.
    fn owner(&self, path: &str, candidate: &Candidate<'_>) -> Option<Owner<'a>> {
        let at = candidate.node.span.start_offset();
        let holds = |method: &&Method| method.name == candidate.method && method.constructor == candidate.constructor && method.start <= at && at < method.end;
        let (declared, method) = self.types.values().flatten().filter(|(own, _)| *own == path).find_map(|(_, declared)| declared.methods.iter().find(holds).map(|method| (*declared, method)))?;
        let parts: Vec<_> = self.parts(declared).collect();
        (parts.len() == 1 || parts.iter().all(|part| part.partial)).then_some(Owner { declared, method })
    }

    /// The declarations of the type `declared` names.
    fn parts(&self, declared: &'a Type) -> impl Iterator<Item = &'a Type> {
        self.types.get(declared.name.as_str()).into_iter().flatten().map(|(_, part)| *part).filter(|part| part.namespace == declared.namespace)
    }

    /// Whether the method of `owner` is the one overload that can take the call.
    fn binds(&self, owner: &Owner<'a>, call: &LiteralArgument<'_>) -> bool {
        let method = owner.method;
        let rivals = self.parts(owner.declared).flat_map(|part| &part.methods);
        takes(&method.parameters, call) && rivals.filter(|m| m.name == method.name && m.constructor == method.constructor && takes(&m.parameters, call)).count() == 1
    }

    /// Whether the type written at `site` as `written` is `owner`.
    fn means(&self, site: &Site<'_, '_>, written: &str, owner: &Type) -> bool {
        let written = written.strip_prefix("global::").unwrap_or(written);
        if site.file.shadowed.contains(written.split('.').next().unwrap_or_default()) {
            return false;
        }
        let Some((prefix, name)) = written.rsplit_once('.') else { return written == owner.name && self.sees(site, owner) };
        name == owner.name && site.enclosing_namespaces().any(|outer| join(outer, prefix) == owner.namespace)
    }

    /// Whether the simple name of `owner` means it in `file`: the innermost enclosing namespace
    /// that has a type of the name wins over the usings.
    fn sees(&self, site: &Site<'_, '_>, owner: &Type) -> bool {
        let namespaces: BTreeSet<&str> = self.types.get(owner.name.as_str()).into_iter().flatten().map(|(_, t)| t.namespace.as_str()).collect();
        if let Some(inner) = site.enclosing_namespaces().find(|outer| !outer.is_empty() && namespaces.contains(outer)) {
            return inner == owner.namespace;
        }
        let imported: Vec<&str> = namespaces.iter().copied().filter(|n| n.is_empty() || site.file.usings.contains(*n) || self.global_usings.contains(n)).collect();
        imported == [owner.namespace.as_str()]
    }
}

/// Whether a call reaches the type that declares the method it names.
impl<'a> Index<'a, '_> {
    /// Whether the receiver of `call` is known to be the type of `owner`.
    fn receives(&self, site: &Site<'_, '_>, call: &LiteralArgument<'_>, owner: &Owner<'a>) -> bool {
        let Some((node, above)) = call.path.split_last() else { return false };
        if site.file.shadowed.contains(&call.method) {
            return false;
        }
        let is_static = owner.method.is_static;
        let Some(receiver) = receiver_of(node) else {
            return encloses(site, above, owner.declared) || is_static && self.imports(site, above, &call.method, owner.declared);
        };
        match receiver.kind.as_str() {
            "object_creation_expression" => !is_static && self.means(site, &created(receiver).unwrap_or_default(), owner.declared),
            "simple_name" if !is_static => self.declared_as(site, above, &text(receiver), owner.declared, true),
            _ if is_static => self.means(site, &text(receiver), owner.declared),
            _ => this_field(receiver).is_some_and(|field| self.declared_as(site, above, &field, owner.declared, false)),
        }
    }

    /// Whether a bare `method(..)` under `above` is the static one of `owner` that `using static`
    /// imports: no enclosing type has a member of the name.
    fn imports(&self, site: &Site<'_, '_>, above: &[&SyntaxNode], method: &str, owner: &Type) -> bool {
        let imported = site.file.statics.iter().map(String::as_str).chain(self.global_statics.iter().copied()).any(|written| self.means_fully(site, written, owner));
        imported && above.iter().filter(|node| TYPES.contains(&node.kind.as_str())).all(|own| !self.may_declare(&name_text(own), method, &mut BTreeSet::new()))
    }

    /// The type a `using static` names is written from the top or from an enclosing namespace.
    fn means_fully(&self, site: &Site<'_, '_>, written: &str, owner: &Type) -> bool {
        let written = written.strip_prefix("global::").unwrap_or(written);
        site.enclosing_namespaces().any(|outer| join(outer, written) == join(&owner.namespace, &owner.name))
    }

    /// Whether a type named `name` or one of its bases has a method `method`, or has a base the
    /// project does not declare.
    fn may_declare<'n>(&'n self, name: &'n str, method: &str, seen: &mut BTreeSet<&'n str>) -> bool {
        if !seen.insert(name) {
            return false;
        }
        let Some(declarations) = self.types.get(name) else { return !is_interface_name(name) };
        declarations.iter().any(|(_, t)| t.methods.iter().any(|m| m.name == method && !m.constructor) || t.bases.iter().any(|base| self.may_declare(base, method, seen)))
    }

    /// Whether the constructor call `call` creates the type `owner`.
    fn constructs(&self, site: &Site<'_, '_>, call: &LiteralArgument<'_>, owner: &Type) -> bool {
        let Some((_, above)) = call.path.split_last() else { return false };
        match call.method.as_str() {
            "this" => encloses(site, above, owner),
            "base" => enclosing(above, &TYPES).and_then(|own| child(own, "class_base")).and_then(|list| child(list, "base_type")).is_some_and(|base| self.means(site, &base_name(base), owner)),
            "" => target_type(above).is_some_and(|written| self.means(site, &written, owner)),
            written => self.means(site, written.split('<').next().unwrap_or_default(), owner),
        }
    }

    /// Whether every declaration of `name` that the call can see says `owner`: those of the calling
    /// member when `locals` and it has some, else the fields and properties of its type.
    fn declared_as(&self, site: &Site<'_, '_>, above: &[&SyntaxNode], name: &str, owner: &Type, locals: bool) -> bool {
        let found = declarations(above, name, locals);
        !found.is_empty() && found.iter().all(|declared| declared.as_deref().is_some_and(|written| self.means(site, written, owner)))
    }
}

/// Whether the code under `above` is in the type `owner`.
fn encloses(site: &Site<'_, '_>, above: &[&SyntaxNode], owner: &Type) -> bool {
    enclosing(above, &TYPES).is_some_and(|own| name_text(own) == owner.name) && site.namespace == owner.namespace
}

fn join(outer: &str, inner: &str) -> String {
    match (outer.is_empty(), inner.is_empty()) {
        (true, _) => inner.to_owned(),
        (_, true) => outer.to_owned(),
        _ => format!("{outer}.{inner}"),
    }
}

/// `IName`: a base an unqualified call cannot reach a member of.
fn is_interface_name(name: &str) -> bool {
    let mut letters = name.chars();
    letters.next() == Some('I') && letters.next().is_some_and(char::is_uppercase)
}

/// The receiver of the call `node`: none for a bare `M(..)`.
fn receiver_of(node: &SyntaxNode) -> Option<&SyntaxNode> {
    let receiver = match node.children.as_slice() {
        [receiver, question, ..] if text(question) == "?" => receiver,
        [callee, ..] => match callee.children.as_slice() {
            [receiver, access, ..] if matches!(text(access).as_str(), "." | "->") => receiver,
            _ => return None,
        },
        [] => return None,
    };
    Some(receiver.children.first().filter(|_| receiver.children.len() == 1).unwrap_or(receiver))
}

/// The `x` of a receiver written `this.x`.
fn this_field(receiver: &SyntaxNode) -> Option<String> {
    let [this, _, field] = receiver.children.as_slice() else { return None };
    (text(this) == "this" && field.kind == "identifier").then(|| text(field))
}

fn enclosing<'t>(path: &[&'t SyntaxNode], kinds: &[&str]) -> Option<&'t SyntaxNode> {
    path.iter().rev().find(|node| kinds.contains(&node.kind.as_str())).copied()
}

/// The type a written type or a creation names, without `?`, `*` and type arguments.
fn type_name(written: &SyntaxNode) -> String {
    let written = text(written);
    let bare = written.split('<').next().unwrap_or_default();
    bare.trim_end_matches(['?', '*']).to_owned()
}

/// The type a base names, without the arguments a primary constructor passes it.
fn base_name(base: &SyntaxNode) -> String {
    type_name(child(base, "type_name").unwrap_or(base))
}

fn created(creation: &SyntaxNode) -> Option<String> {
    child(creation, "type_").map(type_name)
}

/// The written type that a `new(..)` under `above` is the whole initial value of.
fn target_type(above: &[&SyntaxNode]) -> Option<String> {
    let declarator = above.iter().rposition(|node| node.kind.ends_with("variable_declarator"))?;
    // A `new(..)` further inside is an argument or an element, whose type is not this one.
    if above[declarator..].iter().any(|node| matches!(node.kind.as_str(), "argument" | "object_creation_expression" | "lambda_expression")) {
        return None;
    }
    let declaration = above[..declarator].iter().rev().find(|node| matches!(node.kind.as_str(), "local_variable_declaration" | "field_declaration"))?;
    let written = child(declaration, "local_variable_type").unwrap_or(declaration);
    child(written, "type_").map(type_name)
}

/// The written type of each place that gives `name` a meaning for the call under `above`.
fn declarations(above: &[&SyntaxNode], name: &str, locals: bool) -> Vec<Option<String>> {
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
    found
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
