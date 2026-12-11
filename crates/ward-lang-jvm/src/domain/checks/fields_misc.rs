//! Checks on static initialization order, assisted parameters, nested class fields and static writes.
use super::jnodes::{field_names, holder_modifiers, kid, kids, members_of, modifiers};
use super::jsyntax::{assignment_target, assignments};
use super::junit_serial::{annotation_name, annotations};
use super::members::{self, FIELD};
use super::support::{FindBoxed, Hit, all_descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{leaf_text, leaves, text, visits};
use ward_analysis_engine::domain::regex::JavaRegex;

const CLASS: &str = "classDeclaration";

fn regex(source: &str) -> JavaRegex {
    JavaRegex::new(source).unwrap_or_else(|error| panic!("invalid built-in pattern: {error}"))
}

fn has_modifier(member: &SyntaxNode, name: &str) -> bool {
    holder_modifiers(member).iter().any(|m| m == name)
}

fn field_members(class: &SyntaxNode) -> Vec<(&SyntaxNode, &SyntaxNode)> {
    let Some(body) = members::body(class) else {
        return Vec::new();
    };
    members::members(body)
        .into_iter()
        .filter_map(|member| {
            members::declaration(member)
                .filter(|d| d.kind == FIELD)
                .map(|d| (member, d))
        })
        .collect()
}

// ---- static-init-order ----

fn initializer(member: &SyntaxNode) -> String {
    all_descendants(member)
        .into_iter()
        .find(|n| n.kind == "variableInitializer")
        .map(text)
        .unwrap_or_default()
}

fn names_in_set_up(class: &SyntaxNode) -> BTreeSet<String> {
    let Some(body) = members::body(class) else {
        return BTreeSet::new();
    };
    members::members(body)
        .into_iter()
        .filter(|m| {
            let instance_block = kid(m, "block").is_some() && kid(m, "'static'").is_none();
            members::declaration_of(m).kind == members::CONSTRUCTOR || instance_block
        })
        .flat_map(leaves)
        .map(|l| leaf_text(l).to_owned())
        .collect()
}

fn late_final(later: &[(&SyntaxNode, &SyntaxNode)], set_up: &BTreeSet<String>) -> Option<String> {
    let constant = regex("^-?(?:\\d[\\w.]*|\"[^\"]*\"|'[^']*'|true|false)$");
    later
        .iter()
        .filter(|(member, _)| has_modifier(member, "static") && has_modifier(member, "final"))
        .filter(|(member, _)| {
            let written = initializer(member);
            !written.is_empty() && !constant.is_whole_match(&written)
        })
        .flat_map(|(_, declaration)| field_names(declaration))
        .find(|name| set_up.contains(name))
}

/// A static field initialized with its own class while a later static final is still unassigned.
pub fn static_init_order() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == CLASS) {
            let instance = format!("new{}(", super::jnodes::name(visit.node));
            let fields = field_members(visit.node);
            let set_up = names_in_set_up(visit.node);
            for (index, (member, _)) in fields.iter().enumerate() {
                if has_modifier(member, "static")
                    && initializer(member).starts_with(&instance)
                    && let Some(late) = late_final(&fields[index + 1..], &set_up)
                {
                    hits.push(Hit::with(member.span, late));
                }
            }
        }
        hits
    })
}

// ---- assisted-parameters ----

fn type_of(parameter: &SyntaxNode) -> String {
    kid(parameter, "typeType").map(text).unwrap_or_default()
}

fn assisted_key(parameter: &SyntaxNode) -> String {
    annotations(parameter)
        .into_iter()
        .find(|a| annotation_name(a) == "Assisted")
        .map(|a| format!("{}|{}", text(a), type_of(parameter)))
        .unwrap_or_default()
}

/// The second of two `@Assisted` parameters with the same type and value.
pub fn assisted_parameters() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == "formalParameters") {
            let mut parameters = kids(visit.node, "formalParameter");
            for rest in kids(visit.node, "formalParameterList") {
                parameters.extend(kids(rest, "formalParameter"));
            }
            let mut seen = BTreeSet::new();
            for parameter in parameters {
                let key = assisted_key(parameter);
                if !key.is_empty() && !seen.insert(key) {
                    hits.push(Hit::with(parameter.span, type_of(parameter)));
                }
            }
        }
        hits
    })
}

// ---- sealed-field-use ----

/// The use the sealed-field-use check looks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Use {
    /// Written but never read.
    Unread,
    /// Read but never written.
    Unwritten,
    /// Neither read nor written.
    Unused,
}

impl Use {
    /// The mode a rule names.
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "unread" => Some(Self::Unread),
            "unwritten" => Some(Self::Unwritten),
            "unused" => Some(Self::Unused),
            _ => None,
        }
    }
}

fn targets(target: &str, name: &str) -> bool {
    target == name || target.ends_with(&format!(".{name}"))
}

fn step_operand(node: &SyntaxNode) -> String {
    let is_step = |c: &SyntaxNode| c.kind == "'++'" || c.kind == "'--'";
    if is_step(&node.children[0]) {
        text(&node.children[1])
    } else if is_step(&node.children[1]) {
        text(&node.children[0])
    } else {
        String::new()
    }
}

fn other_writes(root: &SyntaxNode, name: &str) -> usize {
    let compound = assignments(root)
        .into_iter()
        .filter(|a| a.children[1].kind != "'='" && targets(&assignment_target(a), name))
        .count();
    let steps = all_descendants(root)
        .into_iter()
        .filter(|n| n.kind == "expression" && n.children.len() == 2)
        .filter(|n| targets(&step_operand(n), name))
        .count();
    compound + steps
}

fn sealed_reported(name: &str, initialized: bool, root: &SyntaxNode, mode: Use) -> bool {
    let mentions = all_descendants(root)
        .into_iter()
        .filter(|n| n.kind == "identifier" && text(n) == name)
        .count();
    let uses = mentions.saturating_sub(1);
    let plain = assignments(root)
        .into_iter()
        .filter(|a| a.children[1].kind == "'='" && targets(&assignment_target(a), name))
        .count();
    let writes = plain + other_writes(root, name);
    let reads = uses.saturating_sub(plain);
    match mode {
        Use::Unread => reads == 0 && (writes > 0 || initialized),
        Use::Unwritten => writes == 0 && !initialized && reads > 0,
        Use::Unused => uses == 0 && !initialized,
    }
}

/// A public or protected field of a private nested class never read, written or used.
pub fn sealed_field_use(mode: Use) -> FindBoxed {
    Box::new(move |root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == CLASS) {
            let nested = visit.ancestors.iter().any(|a| a.kind == CLASS);
            if !nested || !modifiers(&visit).iter().any(|m| m == "private") {
                continue;
            }
            for (member, declaration) in field_members(visit.node) {
                let exposed = has_modifier(member, "public") || has_modifier(member, "protected");
                let annotated = member.children.iter().any(|c| text(c).starts_with('@'));
                if !exposed || annotated {
                    continue;
                }
                let initialized = all_descendants(member)
                    .into_iter()
                    .any(|n| n.kind == "variableInitializer");
                hits.extend(
                    field_names(declaration)
                        .into_iter()
                        .filter(|name| sealed_reported(name, initialized, root, mode))
                        .map(|name| Hit::with(member.span, name)),
                );
            }
        }
        hits
    })
}

// ---- static-write-from-instance ----

fn written(target: &str) -> &str {
    target.strip_prefix("this.").unwrap_or(target)
}

fn is_this_lock(node: &SyntaxNode) -> bool {
    let parts = &node.children;
    node.kind == "statement"
        && parts.len() > 2
        && parts[0].kind == "'synchronized'"
        && text(&parts[2]) == "this"
}

fn static_fields(class: &SyntaxNode) -> BTreeSet<String> {
    field_members(class)
        .into_iter()
        .filter(|(member, _)| has_modifier(member, "static") && !has_modifier(member, "final"))
        .flat_map(|(_, declaration)| field_names(declaration))
        .collect()
}

fn instance_writes(member: &SyntaxNode, statics: &BTreeSet<String>, locked: bool) -> Vec<Hit> {
    if has_modifier(member, "static") {
        return Vec::new();
    }
    let method = members::declaration_of(member);
    let declared: BTreeSet<String> = all_descendants(method)
        .into_iter()
        .filter(|n| n.kind == "variableDeclaratorId")
        .map(text)
        .collect();
    let fields: BTreeSet<&String> = statics.difference(&declared).collect();
    let scopes: Vec<&SyntaxNode> = if !locked || has_modifier(member, "synchronized") {
        vec![method]
    } else {
        all_descendants(method)
            .into_iter()
            .filter(|n| is_this_lock(n))
            .collect()
    };
    let mut hits = Vec::new();
    for scope in scopes {
        for assignment in assignments(scope) {
            let target = assignment_target(assignment);
            if fields.contains(&written(&target).to_owned()) {
                hits.push(Hit::with(assignment.span, written(&target)));
            }
        }
    }
    hits
}

/// A write to a non-final static field from an instance method.
pub fn static_write_from_instance(locked: bool) -> FindBoxed {
    Box::new(move |root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == CLASS) {
            let statics = static_fields(visit.node);
            if statics.is_empty() {
                continue;
            }
            for member in members_of(visit.node)
                .into_iter()
                .filter(|m| m.node.kind == members::METHOD)
            {
                hits.extend(instance_writes(member.holder, &statics, locked));
            }
        }
        hits
    })
}
