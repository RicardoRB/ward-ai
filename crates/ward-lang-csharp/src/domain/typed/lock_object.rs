//! `system-threading-lock-preferred`: a private field that is a plain `object` made with `new`
//! and used for nothing but the expression of `lock` statements, in a project whose language
//! version and every target framework have `System.Threading.Lock` (C# 13, .NET 9). A field the
//! file mentions any other way, in a partial type, or an unknown version gives no finding.

use super::project::{CSHARP_13, NET_9, lang_major, runtime_at_least};
use super::tree::type_declarations;
use super::unused_field::{count, partial_or_laid_out};
use crate::domain::syntax::{child, children, text};
use std::collections::HashMap;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;

pub(super) const KINDS: &[&str] = &["class_declaration", "struct_declaration"];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    if lang_major(types) < Some(CSHARP_13) || !runtime_at_least(types, NET_9) {
        return Vec::new();
    }
    let mut names: HashMap<String, usize> = HashMap::new();
    let mut interpolated = Vec::new();
    count(root, &mut names, &mut interpolated);
    let mut locked: HashMap<String, usize> = HashMap::new();
    locked_names(root, &mut locked);
    let all = type_declarations(root);
    let mut found = Vec::new();
    for decl in all.iter().filter(|d| matches!(d.node.kind.as_str(), "class_declaration" | "struct_declaration") && !partial_or_laid_out(d, &all)) {
        for field in decl.members.iter().filter(|m| m.body.kind == "field_declaration" && !m.attributed && lock_shaped(&m.mods)) {
            let Some(declarator) = lock_declarator(field.body) else { continue };
            let name = child(declarator, "identifier").map(text).unwrap_or_default();
            let uses = locked.get(&name).copied().unwrap_or(0);
            if uses > 0 && names.get(&name).copied() == Some(1 + uses) && !interpolated.iter().any(|s| super::unused_field::mentions(s, &name)) {
                found.push(declarator.span);
            }
        }
    }
    found
}

fn lock_shaped(mods: &std::collections::BTreeSet<String>) -> bool {
    mods.contains("private") || !["public", "protected", "internal", "const", "volatile", "extern"].iter().any(|m| mods.contains(*m))
}

/// The declarator of the only variable of a field `object x = new object();`, or `new()`.
fn lock_declarator(field: &SyntaxNode) -> Option<&SyntaxNode> {
    let ty = text(child(field, "type_")?);
    if !matches!(ty.as_str(), "object" | "Object" | "System.Object") {
        return None;
    }
    let [declarator] = children(child(field, "variable_declarators")?, "variable_declarator").collect::<Vec<_>>()[..] else { return None };
    let init = text(child(declarator, "variable_initializer")?);
    matches!(init.as_str(), "new()" | "newobject()" | "newObject()" | "newSystem.Object()").then_some(declarator)
}

/// How many `lock (name)` statements name each identifier alone.
fn locked_names(node: &SyntaxNode, found: &mut HashMap<String, usize>) {
    if node.kind == "lock_statement" && let Some(expression) = child(node, "expression") {
        let written = text(expression);
        if written.chars().all(|c| c.is_alphanumeric() || c == '_') {
            *found.entry(written).or_default() += 1;
        }
    }
    node.children.iter().for_each(|c| locked_names(c, found));
}
