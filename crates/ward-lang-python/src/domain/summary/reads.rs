//! The objects whose attributes a module reads by a name the code does not spell, as `vars(x)`,
//! `x.__dict__`, `getattr(x, name)`, `inspect.getmembers(x)` or a class that intercepts its
//! attributes. Each is an entry `reads:<scope>:<detail>` among the used names: `own` reads what is
//! set on the object itself, `all` also what its class holds; `detail` names the object as the
//! detail of an attribute symbol does ([`super::objects`]), or is `globals` for the module's own.
//! A write through the namespace and a lookup of one literal name are no such read.

use super::entries::arguments;
use super::objects::object;
use super::owners::Owners;
use crate::domain::fstring::is_f_string;
use crate::domain::syntax::{children, identifier, is_list, text, tokens};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;

const OWN: &str = "reads:own:";
const ALL: &str = "reads:all:";
const GLOBALS: &str = "globals";
/// A class that defines one of these sees every attribute of its instances.
const HOOKS: [&str; 2] = ["__setattr__", "__getattribute__"];
const MEMBER_LISTS: [&str; 2] = ["inspect.getmembers", "inspect.getmembers_static"];
/// The methods of a namespace that only write to it.
const WRITERS: [&str; 3] = ["update", "clear", "__setitem__"];
/// The methods of a namespace that look up the key they are given.
const LOOKUPS: [&str; 4] = ["get", "pop", "setdefault", "__getitem__"];
/// The parts of `left operator right`.
const COMPARISON_PARTS: usize = 3;

/// What the code around an expression does with its value.
#[derive(Clone, Copy, PartialEq)]
enum Usage {
    Read,
    /// The target of an assignment or of `del`.
    Store,
    /// Asked whether it holds one literal name.
    Lookup,
}

/// The `reads:` entries of the module `tree`.
pub(super) fn add(tree: &SyntaxNode, owners: &mut Owners<'_>, found: &mut BTreeSet<String>) {
    Reads { owners, found }.walk(tree, Usage::Read);
}

struct Reads<'r, 'o> {
    owners: &'r mut Owners<'o>,
    found: &'r mut BTreeSet<String>,
}

impl Reads<'_, '_> {
    fn walk(&mut self, node: &SyntaxNode, usage: Usage) {
        if node.kind == "atom_expr" {
            self.expression(node, usage);
        }
        let scope = self.owners.enter(node);
        if node.kind == "classdef" && children(node, "block").into_iter().any(intercepts) {
            self.record(OWN, object(self.owners, &["self"]));
        }
        for (at, child) in node.children.iter().enumerate() {
            let narrowed = self.owners.narrow(node, child);
            self.walk(child, usage_of(node, at, usage));
            self.owners.leave(narrowed);
        }
        self.owners.leave(scope);
    }

    fn record(&mut self, scope: &str, object: Option<String>) {
        self.found.extend(object.map(|object| format!("{scope}{object}")));
    }

    /// Reads each trailer of `primary.name(...)[...]` with what stands before and after it.
    fn expression(&mut self, node: &SyntaxNode, usage: Usage) {
        let start = usize::from(node.children.first().is_some_and(|first| text(first) == "await"));
        for at in start + 1..node.children.len() {
            let holder: Vec<&str> = node.children[start..at].iter().flat_map(tokens).map(text).collect();
            let trailer: Vec<&str> = tokens(&node.children[at]).into_iter().map(text).collect();
            let rest = &node.children[at + 1..];
            match trailer.as_slice() {
                [".", "__dict__"] => self.namespace(object(self.owners, &holder), rest, usage),
                ["(", inside @ .., ")"] => self.call(&holder, &arguments(inside), rest, usage),
                _ => {}
            }
        }
    }

    fn call(&mut self, callee: &[&str], given: &[&[&str]], rest: &[SyntaxNode], usage: Usage) {
        match (self.owners.names().resolve(&callee.concat()).as_str(), given) {
            ("vars", [spelled]) => self.namespace(object(self.owners, spelled), rest, usage),
            ("globals", []) => self.namespace(Some(GLOBALS.to_owned()), rest, usage),
            ("getattr" | "hasattr", [object, name, ..]) => self.by_name(object, name),
            (listing, [spelled, ..]) if MEMBER_LISTS.contains(&listing) => self.record(ALL, object(self.owners, spelled)),
            _ => self.getattribute(callee, given),
        }
    }

    /// `x.__getattribute__(name)` and `object.__getattribute__(x, name)`.
    fn getattribute(&mut self, callee: &[&str], given: &[&[&str]]) {
        let [receiver @ .., ".", "__getattribute__"] = callee else { return };
        match (receiver, given) {
            (["object" | "type"], [object, name]) => self.by_name(object, name),
            (_, [name]) => self.by_name(receiver, name),
            _ => {}
        }
    }

    fn by_name(&mut self, spelled: &[&str], name: &[&str]) {
        if !is_literal(name) {
            self.record(ALL, object(self.owners, spelled));
        }
    }

    fn namespace(&mut self, object: Option<String>, rest: &[SyntaxNode], usage: Usage) {
        if !spells_or_writes(rest, usage) {
            self.record(OWN, object);
        }
    }
}

/// What happens to the child `at` of `node`; a list and a wrapper pass their own use on.
fn usage_of(node: &SyntaxNode, at: usize, usage: Usage) -> Usage {
    let last = node.children.len().saturating_sub(1);
    match node.kind.as_str() {
        "expr_stmt" if at.is_multiple_of(2) && at < last && is_assignment(&node.children[1]) => Usage::Store,
        "del_stmt" => Usage::Store,
        "comparison" if at == last && is_literal_membership(node) => Usage::Lookup,
        _ if is_list(node) || node.children.len() == 1 => usage,
        _ => Usage::Read,
    }
}

fn is_assignment(operator: &SyntaxNode) -> bool {
    text(operator) == "=" || operator.kind == "annassign"
}

/// `"name" in value` and `"name" not in value`.
fn is_literal_membership(node: &SyntaxNode) -> bool {
    let [left, operator, _] = node.children.as_slice() else { return false };
    let words: Vec<&str> = tokens(left).into_iter().map(text).collect();
    node.children.len() == COMPARISON_PARTS && is_literal(&words) && tokens(operator).into_iter().any(|word| text(word) == "in")
}

/// Whether what follows a namespace names one attribute in a literal, or only writes to it.
fn spells_or_writes(rest: &[SyntaxNode], usage: Usage) -> bool {
    let words: Vec<Vec<&str>> = rest.iter().take(2).map(|trailer| tokens(trailer).into_iter().map(text).collect()).collect();
    match usage {
        Usage::Lookup if rest.is_empty() => return true,
        Usage::Store if rest.len() <= 1 => return true,
        _ => {}
    }
    match words.as_slice() {
        [key, ..] if matches!(key.as_slice(), ["[", _, "]"]) => is_literal(&key[1..2]),
        [method, call] => match (method.as_slice(), call.as_slice()) {
            ([".", name], ["(", inside @ .., ")"]) => {
                WRITERS.contains(name) || (LOOKUPS.contains(name) && arguments(inside).first().is_some_and(|key| is_literal(key)))
            }
            _ => false,
        },
        _ => false,
    }
}

/// Whether `words` are one string literal that spells its whole value.
fn is_literal(words: &[&str]) -> bool {
    matches!(words, [word] if word.ends_with(['"', '\'']) && !is_f_string(word))
}

/// Whether a class body, outside its functions and inner classes, defines or assigns a hook.
fn intercepts(node: &SyntaxNode) -> bool {
    match node.kind.as_str() {
        "funcdef" => children(node, "name").into_iter().next().is_some_and(|name| HOOKS.contains(&identifier(name).as_str())),
        "classdef" => false,
        "expr_stmt" => node.children.first().is_some_and(|target| matches!(tokens(target).as_slice(), [name] if HOOKS.contains(&text(name)))),
        _ => node.children.iter().any(intercepts),
    }
}
