//! Fields of private classes that nothing reads.
use crate::domain::checks::node_readers::{has_modifier, field_members};
use crate::domain::checks::jnodes::{
    field_names, modifiers,
};
use crate::domain::checks::jsyntax::{assignment_target, assignments};
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

const CLASS: &str = "classDeclaration";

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
