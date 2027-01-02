//! Static initialization that reads what is not yet assigned.
use crate::domain::checks::node_readers::{has_modifier, field_members};
use ward_analysis_engine::domain::regex::Builtin;
use crate::domain::checks::jnodes::{
    field_names, kid, parameter_types,
};
use crate::domain::checks::members::{self};
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use std::collections::BTreeSet;
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{leaf_text, leaves, text, visits};

const CLASS: &str = "classDeclaration";

fn regex(source: &str) -> Builtin {
    Builtin::new(source)
}

// ---- static-init-order ----

fn initializer(member: &SyntaxNode) -> String {
    all_descendants(member)
        .into_iter()
        .find(|n| n.kind == "variableInitializer")
        .map(text)
        .unwrap_or_default()
}

/// The number of arguments of the call that follows the first `opening` (`new Type(`, `{this(`) in
/// `written`, the compact text of a node.
fn call_arity(written: &str, opening: &str) -> Option<usize> {
    let rest = &written[written.find(opening)? + opening.len()..];
    let (mut depth, mut commas, mut empty, mut quoted) = (0_usize, 0_usize, true, false);
    let mut chars = rest.chars();
    while let Some(c) = chars.next() {
        if quoted {
            match c {
                '\\' => {
                    chars.next();
                }
                '"' => quoted = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => quoted = true,
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' if depth == 0 => return Some(if empty { 0 } else { commas + 1 }),
            ')' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => commas += 1,
            _ => {}
        }
        empty = false;
    }
    None
}

/// Whether the constructor takes `arity` arguments (a variable arity one: `arity` or more, less one).
fn takes(constructor: &SyntaxNode, arity: usize) -> bool {
    let types = parameter_types(constructor);
    match types.last() {
        Some(last) if last.ends_with("...") => arity + 1 >= types.len(),
        _ => types.len() == arity,
    }
}

fn leaf_names(member: &SyntaxNode, names: &mut BTreeSet<String>) {
    names.extend(leaves(member).into_iter().map(|l| leaf_text(l).to_owned()));
}

/// The names read by the instance blocks and by the constructors that `new Type(...)` with `arity`
/// arguments runs, the ones they reach with `this(...)` included.
fn names_in_set_up(class: &SyntaxNode, arity: Option<usize>) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let Some(body) = members::body(class) else {
        return names;
    };
    let members = members::members(body);
    for member in &members {
        if kid(member, "block").is_some() && kid(member, "'static'").is_none() {
            leaf_names(member, &mut names);
        }
    }
    let (mut reached, mut seen) = (arity.into_iter().collect::<Vec<_>>(), BTreeSet::new());
    while let Some(arity) = reached.pop() {
        if !seen.insert(arity) {
            continue;
        }
        for member in &members {
            let declaration = members::declaration_of(member);
            if declaration.kind == members::CONSTRUCTOR && takes(declaration, arity) {
                leaf_names(member, &mut names);
                reached.extend(call_arity(&text(member), "{this("));
            }
        }
    }
    names
}

/// A literal.
static CONSTANT: LazyLock<Builtin> =
    LazyLock::new(|| regex("^-?(?:\\d[\\w.]*|\"[^\"]*\"|'[^']*'|true|false)$"));

fn late_final(later: &[(&SyntaxNode, &SyntaxNode)], set_up: &BTreeSet<String>) -> Option<String> {
    later
        .iter()
        .filter(|(member, _)| has_modifier(member, "static") && has_modifier(member, "final"))
        .filter(|(member, _)| {
            let written = initializer(member);
            !written.is_empty() && !CONSTANT.is_whole_match(&written)
        })
        .flat_map(|(_, declaration)| field_names(declaration))
        .find(|name| set_up.contains(name))
}

/// A static field initialized with its own class while a later static final is still unassigned.
pub fn static_init_order() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == CLASS) {
            let instance = format!("new{}(", crate::domain::checks::jnodes::name(visit.node));
            let fields = field_members(visit.node);
            for (index, (member, _)) in fields.iter().enumerate() {
                let written = initializer(member);
                if has_modifier(member, "static") && written.starts_with(&instance) {
                    let set_up = names_in_set_up(visit.node, call_arity(&written, &instance));
                    if let Some(late) = late_final(&fields[index + 1..], &set_up) {
                        hits.push(Hit::with(member.span, late));
                    }
                }
            }
        }
        hits
    })
}
