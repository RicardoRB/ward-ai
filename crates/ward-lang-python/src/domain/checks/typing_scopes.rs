//! Rules over the names that only a type checker reads: imports under `if TYPE_CHECKING`, type
//! aliases, and class attributes that hide a builtin the class body then reads.
use super::builtin_names::BUILTINS;
use super::extents::{Extent, extent, type_checking_blocks, within};
use super::helpers::{defined_name, of_kinds};
use super::scope_names::base_names;
use crate::domain::flow::{Aliases, import_aliases};
use std::cell::OnceCell;
use super::stdlib::is_standard;
use super::support::Hit;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::scope::{Binding, BindingKind, ReferenceAccess, ScopeKind, UnitScopes};
use ward_analysis_engine::domain::check::{ScopeView, leaves, text};

fn no_builtins(view: &ScopeView) -> UnitScopes {
    view.scopes_in(&BTreeSet::new())
}

fn future_annotations(root: &SyntaxNode) -> bool {
    of_kinds(root, &["import_from"])
        .iter()
        .any(|visit| text(visit.node).starts_with("from__future__import") && text(visit.node).contains("annotations"))
}

fn after(node: &SyntaxNode, token: &str) -> Option<Extent> {
    let at = node.children.iter().position(|c| c.kind == token)?;
    node.children.get(at + 1).and_then(extent)
}

/// The annotations that Python does not evaluate: all of them under `from __future__ import
/// annotations`, and those of local variables always.
fn annotations_not_run(root: &SyntaxNode) -> Vec<Extent> {
    let future = future_annotations(root);
    let mut found = Vec::new();
    for visit in of_kinds(root, &["tfpdef", "funcdef", "annassign"]) {
        let node = visit.node;
        let local = visit.ancestors.iter().any(|a| a.kind == "funcdef");
        let place = match node.kind.as_str() {
            "tfpdef" if future => after(node, "':'"),
            "funcdef" if future => after(node, "'->'"),
            "annassign" if future || local => node.children.get(1).and_then(extent),
            _ => None,
        };
        found.extend(place);
    }
    found
}

fn reads<'a>(scopes: &'a UnitScopes, binding: &Binding) -> Vec<&'a Span> {
    scopes
        .uses_of(binding)
        .into_iter()
        .filter(|usage| usage.access == ReferenceAccess::Read)
        .map(|usage| &usage.span)
        .collect()
}

fn declared_once(scopes: &UnitScopes, binding: &Binding) -> bool {
    scopes.scopes().iter().filter(|s| s.id == binding.scope).all(|s| s.bindings.iter().filter(|b| b.name == binding.name).count() == 1)
}

// ---- runtime-import-in-type-checking-block ----

/// A name imported under `if TYPE_CHECKING:` that the file reads where Python runs the code.
pub fn runtime_import_in_type_checking_block(root: &SyntaxNode, _unit: &SourceUnit, view: &ScopeView) -> Vec<Hit> {
    let blocks = type_checking_blocks(root);
    if blocks.is_empty() {
        return Vec::new();
    }
    let scopes = no_builtins(view);
    let mut quiet = annotations_not_run(root);
    quiet.extend(blocks.iter().copied());
    let mut found: Vec<Hit> = scopes
        .bindings()
        .into_iter()
        .filter(|binding| binding.kind == BindingKind::Import && within(&binding.declaration, &blocks))
        .filter(|binding| declared_once(&scopes, binding))
        .filter(|binding| reads(&scopes, binding).iter().any(|span| !within(span, &quiet)))
        .map(|binding| Hit::with(binding.declaration, binding.name.clone()))
        .collect();
    found.sort_by_key(|hit| hit.span.start_offset());
    found
}

// ---- typing-only-standard-library-import ----

fn module_of(binding: &Binding) -> Option<&str> {
    binding.origin.as_ref().map(|origin| origin.specifier.split('.').next().unwrap_or_default())
}

/// Which kind of module a typing-only import names.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Origin {
    Standard,
    FirstParty,
    ThirdParty,
}

/// Libraries that read the annotations of certain code while it runs (validation, serialization,
/// dependency injection), with the construct whose annotations they evaluate, from their public
/// documentation. An import that only such an annotation names is still used; the annotations of
/// any other function or class in the file are not read by them.
const ANNOTATION_READERS: &[(&str, &str)] = &[
    ("pydantic", "fields and validator signatures of a BaseModel subclass, validate_call and dataclass decorators"),
    ("pydantic_settings", "fields of a BaseSettings subclass"),
    ("sqlmodel", "fields of a SQLModel subclass"),
    ("fastapi", "parameters of a function registered by a route decorator of an app or router"),
    ("typer", "parameters of a function registered by a command or callback decorator of an app"),
    ("msgspec", "fields of a Struct subclass"),
    ("attr", "fields of a class under an attr.s or attr.define decorator"),
    ("attrs", "fields of a class under a define, frozen or mutable decorator"),
    ("cattrs", "classes it structures, which are attrs classes"),
    ("sqlalchemy", "Mapped annotations of a DeclarativeBase subclass"),
    ("beartype", "parameters and return of a function under the beartype decorator"),
    ("typeguard", "parameters and return of a function under the typechecked decorator"),
    ("litestar", "parameters of a route handler under a get, post or route decorator"),
    ("strawberry", "fields of a class under a type or input decorator and resolver signatures"),
    ("injector", "parameters of a function or constructor under the inject decorator"),
];

/// The names the file binds to something of a library of `ANNOTATION_READERS`: its imports, the
/// variables assigned from them (`app = FastAPI()`) and the classes derived from them.
fn reader_names(root: &SyntaxNode, imports: &[&Binding]) -> BTreeSet<String> {
    let mut names: BTreeSet<String> = imports
        .iter()
        .filter(|b| module_of(b).is_some_and(|top| ANNOTATION_READERS.iter().any(|(lib, _)| *lib == top)))
        .map(|b| b.name.clone())
        .collect();
    loop {
        let before = names.len();
        for visit in of_kinds(root, &["classdef"]) {
            let words = leaves(visit.node);
            let header: Vec<&&SyntaxNode> = words.iter().take_while(|w| text(w) != ":").collect();
            if header.iter().any(|w| w.kind == "NAME" && names.contains(&text(w))) {
                names.extend(header.get(1).map(|name| text(name)));
            }
        }
        for visit in of_kinds(root, &["expr_stmt"]) {
            let words = leaves(visit.node);
            let assigned = words.get(1).is_some_and(|w| text(w) == "=");
            if assigned && words[2..].iter().any(|w| w.kind == "NAME" && names.contains(&text(w))) {
                names.insert(text(words[0]));
            }
        }
        if names.len() == before {
            return names;
        }
    }
}

/// The classes derived from, and the functions or classes decorated by, a reader name: the code
/// whose annotations a library of `ANNOTATION_READERS` evaluates.
fn evaluated_by_readers(root: &SyntaxNode, names: &BTreeSet<String>) -> Vec<Extent> {
    let mut regions: Vec<Extent> = Vec::new();
    for visit in of_kinds(root, &["classdef"]) {
        let words = leaves(visit.node);
        let mut header = words.iter().take_while(|w| text(w) != ":");
        if header.any(|w| w.kind == "NAME" && names.contains(&text(w))) {
            regions.extend(extent(visit.node));
        }
    }
    for visit in of_kinds(root, &["decorated"]) {
        let Some((target, decorators)) = visit.node.children.split_last() else { continue };
        let words: Vec<&SyntaxNode> = decorators.iter().flat_map(leaves).collect();
        let named = words.windows(2).any(|pair| text(pair[0]) == "@" && names.contains(&text(pair[1])));
        if named {
            regions.extend(extent(target));
        }
    }
    regions
}

fn origin_of(top: &str, path: &str, modules: &std::collections::BTreeMap<String, BTreeSet<String>>) -> Option<Origin> {
    if top.is_empty() || matches!(top, "typing" | "typing_extensions" | "__future__") {
        None
    } else if is_standard(top) {
        Some(Origin::Standard)
    } else if super::project_modules(path, modules).contains(top) {
        Some(Origin::FirstParty)
    } else {
        Some(Origin::ThirdParty)
    }
}

/// The imports of `wanted` origin that the file reads only in annotations Python does not
/// evaluate. The file must defer its annotations; an annotation that a library of `ANNOTATION_READERS`
/// evaluates counts as a read. For a project module the file must be part of a project whose modules are known.
fn typing_only(root: &SyntaxNode, unit: &SourceUnit, view: &ScopeView, wanted: Origin) -> Vec<Hit> {
    let modules = view.project_modules();
    if !future_annotations(root) || text(root).contains("__all__") || (wanted != Origin::Standard && modules.is_empty()) {
        return Vec::new();
    }
    let scopes = no_builtins(view);
    let blocks = type_checking_blocks(root);
    let mut quiet = annotations_not_run(root);
    quiet.extend(blocks.iter().copied());
    let imports: Vec<&Binding> = scopes
        .bindings()
        .into_iter()
        .filter(|b| b.kind == BindingKind::Import && !within(&b.declaration, &blocks))
        .collect();
    let evaluated = evaluated_by_readers(root, &reader_names(root, &imports));
    let runs = |binding: &Binding| reads(&scopes, binding).iter().any(|span| !within(span, &quiet) || within(span, &evaluated));
    let origin = |binding: &Binding| origin_of(module_of(binding)?, unit.path(), &modules);
    let mut found: Vec<Hit> = imports
        .iter()
        .filter(|b| b.scope == scopes.module().id)
        .filter(|b| origin(b) == Some(wanted))
        .filter(|b| !reads(&scopes, b).is_empty() && !runs(b))
        .filter(|b| !imports.iter().any(|other| module_of(other) == module_of(b) && runs(other)))
        .map(|b| Hit::with(b.declaration, b.name.clone()))
        .collect();
    found.sort_by_key(|hit| hit.span.start_offset());
    found
}

/// A standard library import that the file reads only in annotations Python does not evaluate.
pub fn typing_only_standard_library_import(root: &SyntaxNode, unit: &SourceUnit, view: &ScopeView) -> Vec<Hit> {
    typing_only(root, unit, view, Origin::Standard)
}

/// An import of a module of the project that the file reads only in annotations Python does not evaluate.
pub fn typing_only_first_party_import(root: &SyntaxNode, unit: &SourceUnit, view: &ScopeView) -> Vec<Hit> {
    typing_only(root, unit, view, Origin::FirstParty)
}

/// An import of a library that the file reads only in annotations Python does not evaluate.
pub fn typing_only_third_party_import(root: &SyntaxNode, unit: &SourceUnit, view: &ScopeView) -> Vec<Hit> {
    typing_only(root, unit, view, Origin::ThirdParty)
}

// ---- type aliases ----

/// The value of each `Name: TypeAlias = value` at module or class level, with the statement start.
fn alias_values(root: &SyntaxNode) -> Vec<(&SyntaxNode, usize)> {
    of_kinds(root, &["annassign"])
        .into_iter()
        .filter(|visit| !visit.ancestors.iter().any(|a| a.kind == "funcdef"))
        .filter(|visit| {
            let annotation = visit.node.children.get(1).map(text).unwrap_or_default();
            annotation == "TypeAlias" || annotation.ends_with(".TypeAlias")
        })
        .filter_map(|visit| {
            let at = visit.node.children.iter().position(|c| c.kind == "'='")?;
            Some((visit.node.children.get(at + 1)?, visit.node.span.start_offset()))
        })
        .collect()
}

/// A type alias whose value uses a name that exists only under `if TYPE_CHECKING:`, without quotes.
pub fn unquoted_type_alias(root: &SyntaxNode, _unit: &SourceUnit, view: &ScopeView) -> Vec<Hit> {
    let blocks = type_checking_blocks(root);
    if blocks.is_empty() {
        return Vec::new();
    }
    let scopes = no_builtins(view);
    let mut found = Vec::new();
    for (value, _) in alias_values(root) {
        let Some(place) = extent(value) else { continue };
        found.extend(
            scopes
                .references()
                .iter()
                .filter(|r| r.access == ReferenceAccess::Read && within(&r.span, &[place]))
                .filter(|r| r.resolved.as_ref().is_some_and(|b| b.kind == BindingKind::Import && within(&b.declaration, &blocks)))
                .map(|r| Hit::with(r.span, r.name.clone())),
        );
    }
    found
}

const PLAIN: &[&str] = &["int", "str", "float", "bool", "bytes", "complex", "list", "dict", "set", "frozenset", "tuple", "type", "object"];

fn identifiers(inner: &str) -> Option<Vec<String>> {
    if inner.is_empty() || !inner.chars().all(|c| c.is_alphanumeric() || "_.[], |".contains(c)) {
        return None;
    }
    let mut names = Vec::new();
    let mut word = String::new();
    let mut attribute = false;
    for ch in inner.chars().chain(std::iter::once(' ')) {
        if ch.is_alphanumeric() || ch == '_' {
            word.push(ch);
            continue;
        }
        if !word.is_empty() && !attribute && word != "None" {
            names.push(std::mem::take(&mut word));
        }
        word.clear();
        attribute = ch == '.';
    }
    (!names.is_empty()).then_some(names)
}

/// The modules whose types can be subscripted when the line runs.
const SUBSCRIPTABLE: [&str; 4] = ["typing", "typing_extensions", "collections", "collections.abc"];

/// What the file imports, and its classes that cannot be subscripted, read once when first asked.
struct Subscripts {
    aliases: Aliases,
    plain_classes: BTreeSet<String>,
}

impl Subscripts {
    fn of(root: &SyntaxNode) -> Self {
        let plain_classes = of_kinds(root, &["classdef"])
            .iter()
            .filter(|class| !base_names(class.node).iter().any(|base| base.contains('[')))
            .filter_map(|class| defined_name(class.node))
            .collect();
        Self { aliases: import_aliases(root, None), plain_classes }
    }

    /// Whether the alias value subscripts a name that may be subscripted by a type checker alone: a
    /// name of another library, or a class of the file that is not generic.
    fn needs_quotes(&self, inner: &str) -> bool {
        let mut subscripted = inner
            .match_indices('[')
            .filter_map(|(at, _)| inner[..at].rsplit(|c: char| !(c.is_alphanumeric() || c == '_' || c == '.')).next());
        subscripted.any(|written| {
            let (head, rest) = written.split_once('.').map_or((written, ""), |(head, rest)| (head, rest));
            let Some(target) = self.aliases.get(head) else { return self.plain_classes.contains(written) };
            let name = if rest.is_empty() { target.clone() } else { format!("{target}.{rest}") };
            !name.rsplit_once('.').is_some_and(|(module, _)| SUBSCRIPTABLE.contains(&module))
        })
    }
}

/// A type alias written as a string although every name in it exists when the line runs.
pub fn quoted_type_alias(root: &SyntaxNode, _unit: &SourceUnit, view: &ScopeView) -> Vec<Hit> {
    let scopes = no_builtins(view);
    let blocks = type_checking_blocks(root);
    let subscripts = OnceCell::new();
    let mut found = Vec::new();
    for (value, start) in alias_values(root) {
        let words = leaves(value);
        let [literal] = words.as_slice() else { continue };
        let token = text(literal);
        let inner = token.trim_matches(|c| c == '"' || c == '\'');
        let quoted = token.len() == inner.len() + 2 && literal.kind == "STRING";
        let needed = inner.contains('[') && subscripts.get_or_init(|| Subscripts::of(root)).needs_quotes(inner);
        let Some(names) = (quoted && !needed).then(|| identifiers(inner)).flatten() else { continue };
        let bound = |name: &String| {
            PLAIN.contains(&name.as_str())
                || scopes.module().bindings.iter().any(|b| {
                    b.name == *name && b.declaration.end_offset() <= start && !within(&b.declaration, &blocks)
                })
        };
        if names.iter().all(bound) {
            found.push(Hit::at(literal.span));
        }
    }
    found
}

// ---- builtin-attribute-shadowing ----

/// A class attribute named like a builtin that the class body reads by its bare name.
pub fn builtin_attribute_shadowing(_root: &SyntaxNode, _unit: &SourceUnit, view: &ScopeView) -> Vec<Hit> {
    let scopes = no_builtins(view);
    let classes: Vec<usize> = scopes.scopes().iter().filter(|s| s.kind == ScopeKind::Class).map(|s| s.id).collect();
    let mut found: Vec<Hit> = scopes
        .bindings()
        .into_iter()
        .filter(|b| classes.contains(&b.scope) && BUILTINS.contains(&b.name.as_str()))
        .filter(|b| scopes.uses_of(b).iter().any(|usage| usage.access == ReferenceAccess::Read && usage.scope == b.scope))
        .map(|b| Hit::with(b.declaration, b.name.clone()))
        .collect();
    found.sort_by_key(|hit| hit.span.start_offset());
    found
}
