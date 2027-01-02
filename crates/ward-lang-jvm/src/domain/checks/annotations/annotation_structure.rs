//! A type reported from the annotations on it and on its members, as Error Prone's Dagger, JUnit
//! and Android checks do.
//!
//! A type is selected when every `class-has` pattern matches one of its annotations, no
//! `class-lacks` pattern matches an annotation of it (or of an enclosing type, when asked), and the
//! number of members whose annotations match `members` lies within the bounds. The patterns run
//! over the compact annotation text, such as `@RunWith(Theories.class)`.
use crate::domain::checks::jnodes::name as declared_name;
use crate::domain::checks::jsyntax::modifier_texts;
use crate::domain::checks::tests::junit_serial::superclass;
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use std::collections::HashMap;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, visits};
use ward_analysis_engine::domain::regex::JavaRegex;

const KEYWORDS: [(&str, &str); 5] = [
    ("classDeclaration", "class"),
    ("interfaceDeclaration", "interface"),
    ("enumDeclaration", "enum"),
    ("recordDeclaration", "record"),
    ("annotationTypeDeclaration", "@interface"),
];
const BODIES: [&str; 4] = [
    "classBody",
    "interfaceBody",
    "recordBody",
    "enumBodyDeclarations",
];
const MEMBERS: [&str; 2] = ["classBodyDeclaration", "interfaceBodyDeclaration"];
const WRAPPERS: [&str; 2] = ["memberDeclaration", "interfaceMemberDeclaration"];

/// What a reported type meets.
pub struct Criteria {
    /// Keywords of the declarations that are checked, empty for every kind.
    pub types: Vec<String>,
    /// Patterns that each match an annotation of the type.
    pub class_has: Vec<JavaRegex>,
    /// A pattern no annotation of the type may match.
    pub class_lacks: Option<JavaRegex>,
    /// Whether the annotations of enclosing types count for `class_lacks`.
    pub enclosing: bool,
    /// Whether an abstract class and a class whose superclass the file does not declare are left
    /// alone: the annotation that `class_lacks` looks for is inherited.
    pub inherited: bool,
    /// A pattern an annotation of a member matches, `None` for no condition.
    pub members: Option<JavaRegex>,
    /// Part of the kind of the member's declaration, such as `method`.
    pub member_kind: String,
    /// The fewest such members.
    pub least: usize,
    /// The most such members, `None` for no limit.
    pub most: Option<usize>,
    /// Whether each counted member is reported instead of the type.
    pub report_members: bool,
}

/// The finder of the `annotation-structure` check.
pub fn annotation_structure(criteria: Criteria) -> FindBoxed {
    Box::new(move |root, _| find(root, &criteria))
}

fn keyword(kind: &str) -> Option<&'static str> {
    KEYWORDS.iter().find(|(k, _)| *k == kind).map(|(_, w)| *w)
}

fn find(root: &SyntaxNode, criteria: &Criteria) -> Vec<Hit> {
    let mut hits = Vec::new();
    let classes = if criteria.inherited { visits(root, &|k| k == "classDeclaration") } else { Vec::new() };
    let mut named: HashMap<String, Vec<&Visit<'_>>> = HashMap::new();
    for class in &classes {
        named.entry(declared_name(class.node)).or_default().push(class);
    }
    for visit in visits(root, &|kind| keyword(kind).is_some()) {
        let selected = keyword(&visit.node.kind)
            .is_some_and(|w| criteria.types.is_empty() || criteria.types.iter().any(|t| t == w));
        if selected && own_annotations_meet(&visit, criteria) && !(criteria.inherited && may_inherit(&named, &visit, criteria)) {
            report(
                visit.node,
                &counted(visit.node, criteria),
                criteria,
                &mut hits,
            );
        }
    }
    hits
}

/// Whether the class is abstract, or has a superclass that is not declared here or that has the
/// annotation itself.
fn may_inherit(named: &HashMap<String, Vec<&Visit<'_>>>, visit: &Visit<'_>, criteria: &Criteria) -> bool {
    if visit.ancestors.iter().rev().take(2).any(|holder| modifier_texts(holder).iter().any(|m| m == "abstract")) {
        return true;
    }
    let mut class = visit.node;
    // No chain is longer than the file has classes; one that is goes in a circle of names.
    for _ in 0..named.values().map(Vec::len).sum() {
        let Some(extended) = superclass(class) else {
            return false;
        };
        let Some(base) = named.get(&extended).and_then(|all| all.iter().find(|c| !std::ptr::eq(c.node, class))) else {
            return true;
        };
        if criteria.class_lacks.as_ref().is_some_and(|p| any_match(&annotations_of(&base.ancestors, false), p)) {
            return true;
        }
        class = base.node;
    }
    true
}

fn own_annotations_meet(visit: &Visit<'_>, criteria: &Criteria) -> bool {
    let own = annotations_of(&visit.ancestors, false);
    let lacking = annotations_of(&visit.ancestors, criteria.enclosing);
    criteria.class_has.iter().all(|p| any_match(&own, p))
        && !criteria
            .class_lacks
            .as_ref()
            .is_some_and(|p| any_match(&lacking, p))
}

fn annotations_of(ancestors: &[&SyntaxNode], all: bool) -> Vec<String> {
    let mut texts = Vec::new();
    for ancestor in ancestors.iter().rev() {
        if MEMBERS.contains(&ancestor.kind.as_str()) || ancestor.kind == "typeDeclaration" {
            texts.extend(annotations(ancestor));
            if !all {
                break;
            }
        }
    }
    texts
}

fn annotations(node: &SyntaxNode) -> Vec<String> {
    modifier_texts(node)
        .into_iter()
        .filter(|t| t.starts_with('@'))
        .collect()
}

fn any_match(texts: &[String], pattern: &JavaRegex) -> bool {
    texts.iter().any(|t| pattern.is_match(t))
}

fn counted<'a>(class: &'a SyntaxNode, criteria: &Criteria) -> Vec<&'a SyntaxNode> {
    let Some(members) = &criteria.members else {
        return Vec::new();
    };
    class
        .children
        .iter()
        .filter(|c| BODIES.contains(&c.kind.as_str()))
        .flat_map(|body| body.children.iter())
        .filter(|c| MEMBERS.contains(&c.kind.as_str()))
        .filter(|member| any_match(&annotations(member), members))
        .filter(|member| of_kind(member, &criteria.member_kind))
        .collect()
}

fn of_kind(member: &SyntaxNode, kind: &str) -> bool {
    kind.is_empty()
        || member
            .children
            .iter()
            .filter(|c| WRAPPERS.contains(&c.kind.as_str()))
            .flat_map(|w| w.children.iter())
            .next()
            .is_some_and(|d| d.kind.to_lowercase().contains(kind))
}

fn report(class: &SyntaxNode, members: &[&SyntaxNode], criteria: &Criteria, hits: &mut Vec<Hit>) {
    let within =
        members.len() >= criteria.least && criteria.most.is_none_or(|m| members.len() <= m);
    if !within {
        return;
    }
    if criteria.report_members {
        hits.extend(members.iter().map(|m| Hit::at(m.span)));
    } else {
        hits.push(Hit::at(class.span));
    }
}
