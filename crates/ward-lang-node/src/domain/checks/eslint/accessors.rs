//! The eslint checks of getters and setters in object literals and classes.

use super::tree::{child_of, has_child, leaf_text};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

/// One getter or setter of an object literal or a class body.
struct Accessor<'t> {
    /// The member that holds it: the node a finding is reported at.
    member: &'t SyntaxNode,
    /// The member name, with `static ` before it for a static class member.
    name: String,
    setter: bool,
    /// The place of the member among the members of its container.
    position: usize,
}

fn accessor_of(member: &SyntaxNode, position: usize) -> Option<Accessor<'_>> {
    let declaration = ["propertyMemberDeclaration", "methodDefinition"]
        .iter()
        .find_map(|kind| child_of(member, kind))
        .unwrap_or(member);
    let (head, setter) = head_of(declaration)?;
    let name = leaf_text(child_of(head, "classElementName")?);
    let base = child_of(declaration, "propertyMemberBase");
    let is_static = base.is_some_and(|base| has_child(base, "'static'"))
        || member.children.iter().any(|child| child.kind == "identifier" && leaf_text(child) == "static");
    Some(Accessor {
        member,
        name: format!("{}{name}", if is_static { "static " } else { "" }),
        setter,
        position,
    })
}

/// The `getter` or `setter` node of a member, which the TypeScript tree wraps in an accessor
/// node and the JavaScript tree holds directly.
fn head_of(declaration: &SyntaxNode) -> Option<(&SyntaxNode, bool)> {
    [("getter", false), ("setter", true)].iter().find_map(|(kind, setter)| {
        let accessor = if *setter { "setAccessor" } else { "getAccessor" };
        child_of(declaration, kind)
            .or_else(|| child_of(declaration, accessor).and_then(|inner| child_of(inner, kind)))
            .map(|head| (head, *setter))
    })
}

/// The accessors of every object literal and class body of the tree, one list for each.
fn containers<'t>(node: &'t SyntaxNode, found: &mut Vec<Vec<Accessor<'t>>>) {
    let members = match node.kind.as_str() {
        "objectLiteral" => Some("propertyAssignment"),
        "classTail" => Some("classElement"),
        _ => None,
    };
    if let Some(kind) = members {
        let list: Vec<Accessor<'t>> = node
            .children
            .iter()
            .filter(|member| member.kind == kind)
            .enumerate()
            .filter_map(|(position, member)| accessor_of(member, position))
            .collect();
        if !list.is_empty() {
            found.push(list);
        }
    }
    for child in &node.children {
        containers(child, found);
    }
}

/// Reports a setter that has no getter of the same name beside it, like ESLint `accessor-pairs`.
#[derive(Debug, Clone)]
pub struct AccessorPairsCheck {
    message: String,
}

impl AccessorPairsCheck {
    /// The check.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

impl RuleCheck for AccessorPairsCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut lists = Vec::new();
        containers(root, &mut lists);
        lists
            .iter()
            .flat_map(|list| {
                list.iter()
                    .filter(|accessor| accessor.setter)
                    .filter(|setter| {
                        !list.iter().any(|other| !other.setter && other.name == setter.name)
                    })
                    .map(|setter| RuleMatch::at(setter.member.span, self.message.clone()))
            })
            .collect()
    }
}

/// Reports a getter and a setter of one name that are not next to each other, like ESLint
/// `grouped-accessor-pairs`: the later of the two is reported.
#[derive(Debug, Clone)]
pub struct GroupedAccessorPairsCheck {
    message: String,
}

impl GroupedAccessorPairsCheck {
    /// The check.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

impl RuleCheck for GroupedAccessorPairsCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut lists = Vec::new();
        containers(root, &mut lists);
        let mut matches = Vec::new();
        for list in &lists {
            for (later_index, later) in list.iter().enumerate() {
                let earlier = list[..later_index]
                    .iter()
                    .rfind(|other| other.name == later.name && other.setter != later.setter);
                if earlier.is_some_and(|other| other.position + 1 != later.position) {
                    matches.push(RuleMatch::at(later.member.span, self.message.clone()));
                }
            }
        }
        matches
    }
}
