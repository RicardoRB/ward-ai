//! The check of the private properties of a class that nothing changes after the constructor.
//!
//! shortcut: a write through any `.name` counts as a write to the property of that name, whatever
//! the object, and a parameter property is not looked at; upgrade with the type of the object.

use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_engine::domain::check::{leaves, text, visits};

const SINGLE: &str = "singleExpression";
const MEMBER: &str = "propertyMemberDeclaration";

/// The kinds that start a function of their own, whose body may run long after the constructor.
const FUNCTIONS: [&str; 4] = [
    "anonymousFunction",
    "arrowFunctionDeclaration",
    "functionDeclaration",
    "methodDefinition",
];

fn child<'t>(node: &'t SyntaxNode, kind: &str) -> Option<&'t SyntaxNode> {
    node.children.iter().find(|part| part.kind == kind)
}

/// The name a member access `owner.name` reads, when the node is one.
fn accessed(node: &SyntaxNode) -> Option<String> {
    if node.kind != SINGLE {
        return None;
    }
    match node.children.as_slice() {
        [_, dot, name] if matches!(dot.kind.as_str(), "'.'" | "'?.'") => Some(text(name)),
        [_, dot, hash, name] if dot.kind == "'.'" && hash.kind == "'#'" => Some(format!("#{}", text(name))),
        _ => None,
    }
}

/// Every name accessed as a member at or below the node.
fn accessed_names(node: &SyntaxNode, names: &mut BTreeSet<String>) {
    names.extend(accessed(node));
    node.children.iter().for_each(|part| accessed_names(part, names));
}

/// Whether the node writes to its first or last operand: an assignment, an increment or a delete.
fn written_operand(node: &SyntaxNode) -> Option<&SyntaxNode> {
    if node.kind == "bindingPattern" {
        return Some(node);
    }
    if node.kind != SINGLE {
        return None;
    }
    match node.children.as_slice() {
        [target, operator, _]
            if operator.kind == "assignmentOperator" || operator.kind == "'='" =>
        {
            Some(target)
        }
        [mark, target] if matches!(mark.kind.as_str(), "'++'" | "'--'" | "'delete'") => Some(target),
        [target, mark] if matches!(mark.kind.as_str(), "'++'" | "'--'") => Some(target),
        _ => None,
    }
}

/// The names written in the class: inside the constructor, and anywhere else.
#[derive(Default)]
struct Writes {
    in_constructor: BTreeSet<String>,
    elsewhere: BTreeSet<String>,
}

impl Writes {
    fn collect(&mut self, node: &SyntaxNode, in_constructor: bool) {
        if let Some(target) = written_operand(node) {
            let names = if in_constructor { &mut self.in_constructor } else { &mut self.elsewhere };
            accessed_names(target, names);
        }
        let inside = match node.kind.as_str() {
            "constructorDeclaration" => true,
            kind if FUNCTIONS.contains(&kind) => false,
            _ => in_constructor,
        };
        for part in &node.children {
            self.collect(part, inside);
        }
    }
}

/// The private property of the element that has no modifier but `private`, with its name.
fn private_property(element: &SyntaxNode) -> Option<(&SyntaxNode, String)> {
    if child(element, "decoratorList").is_some() {
        return None;
    }
    let member = child(element, MEMBER)?;
    if member.children.iter().any(|part| matches!(part.kind.as_str(), "callSignature" | "getAccessor" | "setAccessor")) {
        return None;
    }
    let modifiers: Vec<String> = child(member, "propertyMemberBase")
        .map(|base| leaves(base).into_iter().map(text).collect())
        .unwrap_or_default();
    if modifiers.iter().any(|word| word == "readonly") {
        return None;
    }
    if let Some(private) = child(member, "privateIdentifier") {
        return Some((private, text(private)));
    }
    let name = child(member, "propertyName")?;
    modifiers.iter().any(|word| word == "private").then(|| (name, text(name)))
}

/// A private property that is set where it is declared or in the constructor and never changed
/// after it.
#[must_use]
pub fn unreassigned_private_members(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Span> {
    visits(root, &|kind| kind == "classTail")
        .into_iter()
        .flat_map(|visit| {
            let mut writes = Writes::default();
            writes.collect(visit.node, false);
            visit
                .node
                .children
                .iter()
                .filter(|element| element.kind == "classElement")
                .filter_map(|element| {
                    let (name, written) = private_property(element)?;
                    let initialized = child(child(element, MEMBER)?, "initializer").is_some();
                    let bare = written.trim_start_matches('#');
                    let set_once = initialized || writes.in_constructor.contains(&written) || writes.in_constructor.contains(bare);
                    let changed = writes.elsewhere.contains(&written) || writes.elsewhere.contains(bare);
                    (set_once && !changed).then_some(name.span)
                })
                .collect::<Vec<_>>()
        })
        .collect()
}
