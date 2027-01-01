//! Which built-in collection a receiver certainly holds. A method name such as `remove` or `append`
//! says nothing about it, so a rule that depends on the collection asks here and reports only what
//! the file proves: every binding of the name, or of `self.name` in its class, must agree.
use super::helpers::unwrap_any;
use super::name_table::{Bind, NameTable};
use super::statement_readers::call_arguments;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::text;

/// The number of names a value is followed through.
const DEPTH: usize = 4;
/// The typing names whose subscript lists the types a value may have.
const UNIONS: [&str; 3] = ["typing.Optional", "typing.Union", "typing_extensions.Optional"];

/// What a receiver certainly holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Held {
    List,
    Set,
    Other,
    Unknown,
}

/// What a receiver, the parts before the method, holds where a node with `ancestors` reads it.
pub(super) fn held(table: &NameTable<'_>, ancestors: &[&SyntaxNode], receiver: &[&SyntaxNode]) -> Held {
    let scope = table.scope_at(ancestors);
    match receiver {
        [atom] => name_of(atom).map_or(Held::Unknown, |name| by_name(table, scope, &name, 0)),
        [atom, trailer] if text(atom) == "self" => match trailer.children.as_slice() {
            [dot, name] if text(dot) == "." => agreed(table, &table.attribute(scope, &text(name)), 0),
            _ => Held::Unknown,
        },
        _ => Held::Unknown,
    }
}

fn name_of(node: &SyntaxNode) -> Option<String> {
    let leaf = unwrap_any(node);
    (leaf.kind == "NAME").then(|| text(leaf))
}

fn by_name(table: &NameTable<'_>, scope: usize, name: &str, depth: usize) -> Held {
    table.lookup(scope, name).map_or(Held::Unknown, |binds| agreed(table, binds, depth))
}

/// The one collection that every binding holds; a binding that says nothing is skipped, as `None`
/// is, since the name then holds the collection or nothing.
fn agreed(table: &NameTable<'_>, binds: &[Bind<'_>], depth: usize) -> Held {
    let mut found = None;
    for bind in binds {
        let held = match *bind {
            Bind::Value { value, .. } if text(value) == "None" => continue,
            Bind::Value { value, scope } => of_value(table, scope, value, depth),
            // Annotations name types that the module imports, so they are read at module level.
            Bind::Annotation(annotation) => of_annotation(table, table.scope_at(&[]), annotation),
            Bind::Kept => continue,
            Bind::Class { .. } | Bind::Import(_) | Bind::Other => Held::Unknown,
        };
        if found.is_some_and(|earlier| earlier != held) {
            return Held::Unknown;
        }
        found = Some(held);
    }
    found.unwrap_or(Held::Unknown)
}

fn of_value(table: &NameTable<'_>, scope: usize, value: &SyntaxNode, depth: usize) -> Held {
    let node = unwrap_any(value);
    match node.kind.as_str() {
        "atom" => of_display(table, scope, node, depth),
        "atom_expr" => of_call(table, scope, node),
        "NAME" if depth < DEPTH => by_name(table, scope, &text(node), depth + 1),
        _ => Held::Unknown,
    }
}

/// A list, set or dictionary display or comprehension, or a parenthesized value.
fn of_display(table: &NameTable<'_>, scope: usize, atom: &SyntaxNode, depth: usize) -> Held {
    let open = atom.children.first().map(text);
    match open.as_deref() {
        Some("[") => Held::List,
        Some("{") => atom.children.get(1).filter(|c| c.kind == "dictorsetmaker").map_or(Held::Other, |inside| {
            let keyed = inside.children.iter().any(|c| matches!(text(c).as_str(), ":" | "**"));
            if keyed { Held::Other } else { Held::Set }
        }),
        Some("(") => match atom.children.as_slice() {
            [_, inner, _] if inner.kind != "testlist_comp" => of_value(table, scope, inner, depth),
            _ => Held::Other,
        },
        _ => Held::Unknown,
    }
}

/// A call of a built-in constructor.
fn of_call(table: &NameTable<'_>, scope: usize, call: &SyntaxNode) -> Held {
    let [function, arguments] = call.children.as_slice() else {
        return Held::Unknown;
    };
    if call_arguments(arguments).is_none() {
        return Held::Unknown;
    }
    let name = text(function);
    match name.as_str() {
        "list" | "sorted" if table.is_builtin(scope, &name) => Held::List,
        "set" if table.is_builtin(scope, &name) => Held::Set,
        "dict" | "tuple" | "frozenset" if table.is_builtin(scope, &name) => Held::Other,
        _ => Held::Unknown,
    }
}

/// What an annotation says: a built-in, a typing name, or an optional one of those.
fn of_annotation(table: &NameTable<'_>, scope: usize, annotation: &SyntaxNode) -> Held {
    let node = unwrap_any(annotation);
    if node.children.iter().any(|c| text(c) == "|") {
        let members = node.children.iter().filter(|c| text(c) != "|");
        return of_union(table, scope, members);
    }
    if node.kind == "NAME" {
        return of_type_name(table, scope, &text(node));
    }
    if node.kind != "atom_expr" {
        return Held::Unknown;
    }
    let Some((last, head)) = node.children.split_last() else {
        return Held::Unknown;
    };
    let subscripted = last.children.first().is_some_and(|c| text(c) == "[");
    let name: String = if subscripted { head } else { &node.children[..] }.iter().map(text).collect();
    if subscripted && table.imported_as_one_of(scope, &name, &UNIONS) {
        return last.children.get(1).map_or(Held::Unknown, |inside| of_union(table, scope, subscripts(inside)));
    }
    of_type_name(table, scope, &name)
}

/// The items between the brackets of a subscript.
fn subscripts(inside: &SyntaxNode) -> impl Iterator<Item = &SyntaxNode> {
    let items = if inside.kind == "subscriptlist" { inside.children.as_slice() } else { std::slice::from_ref(inside) };
    items.iter().filter(|item| text(item) != ",")
}

fn of_union<'t>(table: &NameTable<'_>, scope: usize, members: impl Iterator<Item = &'t SyntaxNode>) -> Held {
    let mut found = None;
    for member in members.filter(|member| text(member) != "None") {
        let held = of_annotation(table, scope, member);
        if found.is_some_and(|earlier| earlier != held) {
            return Held::Unknown;
        }
        found = Some(held);
    }
    found.unwrap_or(Held::Unknown)
}

fn of_type_name(table: &NameTable<'_>, scope: usize, name: &str) -> Held {
    if matches!(name, "list" | "set") && table.is_builtin(scope, name) {
        return if name == "list" { Held::List } else { Held::Set };
    }
    let Some(targets) = table.imported(scope, name) else {
        return Held::Unknown;
    };
    let mut held = targets.iter().map(|target| of_imported(target));
    let first = held.next().unwrap_or(Held::Unknown);
    if held.all(|other| other == first) { first } else { Held::Unknown }
}

/// What the type that an import names holds.
fn of_imported(target: &str) -> Held {
    match target {
        "typing.List" | "typing_extensions.List" | "builtins.list" => Held::List,
        "typing.Set" | "typing.MutableSet" | "collections.abc.MutableSet" | "typing_extensions.Set" | "builtins.set" => Held::Set,
        _ => Held::Unknown,
    }
}
