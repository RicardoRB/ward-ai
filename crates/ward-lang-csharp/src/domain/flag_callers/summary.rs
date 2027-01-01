//! What the flag parameter check keeps of one file, read from its tree alone: the types it
//! declares, its flag parameters, its calls with a literal and what its `using` directives give.

use crate::domain::smells::{Arguments, Candidate, FileFlags, LiteralArgument, Parameter, callable, file_flags, parameters};
use crate::domain::syntax::{child, children, name_text, sole_descendant, text};
use std::collections::{BTreeSet, HashMap};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

const TYPES: [&str; 7] = ["union_declaration", "class_declaration", "struct_declaration", "record_declaration", "interface_declaration", "enum_declaration", "delegate_declaration"];
/// The nodes that declare a type with their modifiers.
const DECLARERS: [&str; 2] = ["type_declaration", "member_declaration"];
/// What a written receiver or type has that no name of a type or a namespace has.
const NOT_IN_A_NAME: [char; 5] = ['(', '[', '{', '"', '\''];

/// A method or a constructor of a type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Method {
    pub name: String,
    pub constructor: bool,
    pub is_static: bool,
    pub parameters: Vec<Parameter>,
}

/// One declaration of a type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Type {
    pub name: String,
    pub namespace: String,
    pub partial: bool,
    pub bases: Vec<String>,
    pub methods: Vec<Method>,
}

/// A flag parameter of the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Flag {
    pub method: String,
    pub constructor: bool,
    /// The position of the parameter.
    pub index: usize,
    pub name: String,
    pub span: Span,
    /// Whether a call of its own file flags it.
    pub flags_itself: bool,
    /// The type of the file, and the method of that type, that hold it.
    pub owner: Option<(usize, usize)>,
}

/// What a call names that decides whether it reaches a type.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Target {
    /// A bare `M(..)`.
    Bare,
    /// `new T(..).M(..)`, with `T`.
    Creation(String),
    /// Any other receiver: the written text, none when it cannot name a type, and the types that
    /// the declarations of an instance receiver write, empty when one of them cannot be told or
    /// there is none.
    Receiver { written: Option<String>, declared: Vec<String> },
    /// `: this(..)`.
    This,
    /// Any other constructor call, with the written type it creates.
    Construct(String),
}

impl Target {
    pub(super) const fn constructs(&self) -> bool {
        matches!(self, Self::This | Self::Construct(_))
    }
}

/// A literal `true` or `false` passed to a call, with where the call is written.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Call {
    /// The method; empty for a constructor.
    pub method: String,
    pub arguments: Arguments,
    pub namespace: String,
    /// The names of the types around the call, outermost first.
    pub enclosing: Vec<String>,
    pub target: Target,
}

/// What one file contributes to the check.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Summary {
    pub types: Vec<Type>,
    pub flags: Vec<Flag>,
    /// The calls that may reach a type, each once.
    pub calls: BTreeSet<Call>,
    pub usings: BTreeSet<String>,
    pub global_usings: BTreeSet<String>,
    /// The types `using static` and `global using static` name.
    pub statics: BTreeSet<String>,
    pub global_statics: BTreeSet<String>,
    /// The names a `using N = ..;` of the file gives another meaning, and its local functions.
    pub shadowed: BTreeSet<String>,
}

impl Summary {
    /// The summary of the file whose tree is `root`.
    pub(super) fn read(root: &SyntaxNode) -> Self {
        let mut reader = Reader::default();
        reader.visit(root, "", false);
        let flags = file_flags(root);
        reader.summary.flags = flags.candidates.iter().map(|candidate| reader.flag(&flags, candidate)).collect();
        reader.read_calls(&flags.calls);
        reader.summary
    }
}

/// The offsets of each method of each declared type, in the order of the summary's types.
type Offsets = Vec<Vec<(usize, usize)>>;

/// The type names that the declarations of a name write, by the offsets of the member or the type
/// body that holds them, then by the name.
type Bound = HashMap<(usize, usize), HashMap<String, Vec<Option<String>>>>;

#[derive(Default)]
struct Reader {
    summary: Summary,
    offsets: Offsets,
    /// The namespace of the file: the last one it declares.
    namespace: String,
    /// What the members and the type bodies bind, so that many calls of one member walk it once.
    locals: Bound,
    fields: Bound,
}

impl Reader {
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
                self.summary.shadowed.insert(child(node, "member_name").or_else(|| child(node, "identifier")).map(text).unwrap_or_default());
            }
            kind if TYPES.contains(&kind) => self.declare(node, &namespace, partial),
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
        let summary = &mut self.summary;
        if let Some((alias, _)) = target.split_once('=') {
            summary.shadowed.insert(alias.to_owned());
        } else if let Some(imported) = node.children.iter().any(|c| text(c) == "static").then(|| target.strip_prefix("static")).flatten() {
            let set = if global { &mut summary.global_statics } else { &mut summary.statics };
            set.insert(imported.to_owned());
        } else {
            let set = if global { &mut summary.global_usings } else { &mut summary.usings };
            set.insert(target.to_owned());
        }
    }

    fn declare(&mut self, node: &SyntaxNode, namespace: &str, partial: bool) {
        let body = child(node, "class_body").or_else(|| child(node, "struct_body")).or_else(|| child(node, "interface_body"));
        let members = body.into_iter().flat_map(|body| children(body, "member_declaration"));
        let (methods, offsets): (Vec<Method>, Vec<(usize, usize)>) = members.filter_map(declared_method).unzip();
        let bases = child(node, "class_base").into_iter().flat_map(|list| children(list, "base_type")).map(base_name);
        self.summary.types.push(Type { name: name_text(node), namespace: namespace.to_owned(), partial, bases: bases.collect(), methods });
        self.offsets.push(offsets);
    }

    fn flag(&self, flags: &FileFlags<'_>, candidate: &Candidate<'_>) -> Flag {
        Flag {
            method: candidate.method.clone(),
            constructor: candidate.constructor,
            index: candidate.index,
            name: candidate.name.clone(),
            span: candidate.node.span,
            flags_itself: flags.flags_itself(candidate),
            owner: self.owner(candidate),
        }
    }

    /// The declared method that holds `candidate`.
    fn owner(&self, candidate: &Candidate<'_>) -> Option<(usize, usize)> {
        let at = candidate.node.span.start_offset();
        self.summary.types.iter().zip(&self.offsets).enumerate().find_map(|(declared, (own, offsets))| {
            let holds = |(method, &(start, end)): (&Method, &(usize, usize))| method.name == candidate.method && method.constructor == candidate.constructor && start <= at && at < end;
            own.methods.iter().zip(offsets).position(holds).map(|method| (declared, method))
        })
    }

    /// Keeps the calls that may reach a type; a namespace block is known only after the whole file
    /// is read.
    fn read_calls(&mut self, calls: &[LiteralArgument<'_>]) {
        for call in calls {
            let Some((node, above)) = call.path.split_last() else { continue };
            let target = if call.constructor { constructed(&call.method, above) } else { self.receiver(node, above) };
            let Some(target) = target else { continue };
            let method = if call.constructor { String::new() } else { call.method.clone() };
            let enclosing = above.iter().filter(|node| TYPES.contains(&node.kind.as_str())).map(|own| name_text(own)).collect();
            self.summary.calls.insert(Call { method, arguments: call.arguments.clone(), namespace: self.namespace_at(&call.path), enclosing, target });
        }
    }

    /// The namespace of the code under `above`: the namespace blocks around it, else the
    /// file-scoped one.
    fn namespace_at(&self, above: &[&SyntaxNode]) -> String {
        let blocks = above.iter().filter(|node| node.kind == "namespace_declaration").filter_map(|node| child(node, "qualified_identifier").map(text));
        let written = blocks.fold(String::new(), |outer, inner| join(&outer, &inner));
        if written.is_empty() { self.namespace.clone() } else { written }
    }

    /// What the receiver of the method call `node` under `above` says; none when it can reach no type.
    fn receiver(&mut self, node: &SyntaxNode, above: &[&SyntaxNode]) -> Option<Target> {
        let Some(receiver) = receiver_of(node) else { return Some(Target::Bare) };
        if receiver.kind == "object_creation_expression" {
            return Some(Target::Creation(created(receiver).unwrap_or_default()));
        }
        let written = text(receiver);
        let declared = if receiver.kind == "simple_name" {
            self.declarations(above, &written, true)
        } else {
            this_field(receiver).map_or_else(Vec::new, |field| self.declarations(above, &field, false))
        };
        let written = may_name(&written).then_some(written);
        (written.is_some() || !declared.is_empty()).then_some(Target::Receiver { written, declared })
    }

    /// The written types of the places that give `name` a meaning for the call under `above`: those
    /// of the calling member when `locals` and it has some, else the fields and properties of its
    /// type. Empty when there is none or one cannot be told.
    fn declarations(&mut self, above: &[&SyntaxNode], name: &str, locals: bool) -> Vec<String> {
        let member = enclosing(above, &["member_declaration"]).filter(|_| locals);
        let in_member = member.map(|member| remembered(&mut self.locals, member, name, |found| bindings(member, name, &mut Vec::new(), found)));
        let found = match in_member {
            Some(found) if !found.is_empty() => found,
            _ => self.in_type(above, name),
        };
        let types: Option<BTreeSet<String>> = found.into_iter().collect();
        types.unwrap_or_default().into_iter().collect()
    }

    fn in_type(&mut self, above: &[&SyntaxNode], name: &str) -> Vec<Option<String>> {
        let body = enclosing(above, &TYPES).and_then(|own| child(own, "class_body").or_else(|| child(own, "struct_body")));
        body.map_or_else(Vec::new, |body| remembered(&mut self.fields, body, name, |found| field_bindings(body, name, found)))
    }
}

/// The answer of `read` for `name` under `node`, read once.
fn remembered(known: &mut Bound, node: &SyntaxNode, name: &str, read: impl FnOnce(&mut Vec<Option<String>>)) -> Vec<Option<String>> {
    let names = known.entry((node.span.start_offset(), node.span.end_offset())).or_default();
    if let Some(found) = names.get(name) {
        return found.clone();
    }
    let mut found = Vec::new();
    read(&mut found);
    names.insert(name.to_owned(), found.clone());
    found
}

/// Whether `written` can be the name of a type or a namespace.
fn may_name(written: &str) -> bool {
    !written.contains(NOT_IN_A_NAME)
}

/// What the constructor call of `method` under `above` creates; none when it names no type.
fn constructed(method: &str, above: &[&SyntaxNode]) -> Option<Target> {
    let written = match method {
        "this" => return Some(Target::This),
        "base" => enclosing(above, &TYPES).and_then(|own| child(own, "class_base")).and_then(|list| child(list, "base_type")).map(base_name),
        "" => target_type(above),
        written => Some(written.split('<').next().unwrap_or_default().to_owned()),
    };
    written.filter(|written| may_name(written)).map(Target::Construct)
}

fn declared_method(member: &SyntaxNode) -> Option<(Method, (usize, usize))> {
    let (method, constructor) = callable(member)?;
    let declared = Method {
        name: if constructor { name_text(method) } else { child(method, "member_name").map(text)? },
        constructor,
        is_static: children(member, "modifier").any(|m| text(m) == "static"),
        parameters: child(method, "parameter_list").map(parameters).unwrap_or_default(),
    };
    Some((declared, (method.span.start_offset(), method.span.end_offset())))
}

pub(super) fn join(outer: &str, inner: &str) -> String {
    match (outer.is_empty(), inner.is_empty()) {
        (true, _) => inner.to_owned(),
        (_, true) => outer.to_owned(),
        _ => format!("{outer}.{inner}"),
    }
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

/// The bindings of `name` by the fields and properties of the type body `body`.
fn field_bindings(body: &SyntaxNode, name: &str, found: &mut Vec<Option<String>>) {
    for member in children(body, "member_declaration") {
        let data = child(member, "member_body").and_then(|b| child(b, "field_declaration").or_else(|| child(b, "property_declaration")));
        if let Some(data) = data {
            bindings(data, name, &mut vec![member], found);
        }
    }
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
