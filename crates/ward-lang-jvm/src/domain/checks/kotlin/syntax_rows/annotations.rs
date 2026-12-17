//! The finders that read where annotations stand: on lines of their own, or on the line of the
//! declaration they annotate.
use super::{Options, child};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::visits;
use ward_analysis_engine::domain::rule::RuleMatch;

const NEWLINE: &str = "NL";
const DECLARATIONS: [&str; 5] = [
    "classDeclaration",
    "objectDeclaration",
    "functionDeclaration",
    "secondaryConstructor",
    "propertyDeclaration",
];

/// An annotation of a modifier list, with the node that follows it on the same line or the next.
struct Placed<'a> {
    annotation: &'a SyntaxNode,
    /// Whether the token after the annotation is on the line where the annotation ends.
    same_line: bool,
    /// Whether the first node after the annotations of the list, the modifier or the declaration
    /// keyword, is on the line where the annotation ends.
    with_declaration: bool,
    /// How many annotations the declaration has.
    siblings: usize,
}

fn placed(root: &SyntaxNode) -> Vec<Placed<'_>> {
    let mut found = Vec::new();
    for visit in visits(root, &|kind| DECLARATIONS.contains(&kind)) {
        let declaration = visit.node;
        let Some(at) = declaration.children.iter().position(|c| c.kind == "modifierList" || c.kind == "functionModifierList") else {
            continue;
        };
        let list = &declaration.children[at];
        let after = declaration.children[at + 1..].iter().find(|c| c.kind != NEWLINE);
        let annotated: Vec<usize> = (0..list.children.len()).filter(|&i| list.children[i].kind == "annotations").collect();
        for &index in &annotated {
            let Some(next) = list.children[index + 1..].iter().find(|c| c.kind != NEWLINE).or(after) else {
                continue;
            };
            let Some(annotation) = child(&list.children[index], "annotation") else { continue };
            let declared = list.children[index + 1..].iter().find(|c| c.kind != NEWLINE && c.kind != "annotations").or(after);
            found.push(Placed {
                annotation,
                same_line: next.span.start_line() == annotation.span.end_line(),
                with_declaration: declared.is_some_and(|d| d.span.start_line() == annotation.span.end_line()),
                siblings: annotated.len(),
            });
        }
    }
    found
}

/// An annotation that shares its line with what follows, unless it is the only annotation of the
/// declaration and takes no arguments.
#[must_use]
pub fn annotation_location(root: &SyntaxNode, options: &Options) -> Vec<RuleMatch> {
    placed(root)
        .into_iter()
        .filter(|p| p.with_declaration && (p.siblings > 1 || child(p.annotation, "valueArguments").is_some()))
        .map(|p| RuleMatch::at(p.annotation.span, options.say("")))
        .collect()
}

/// An annotation that stands on a line of its own, apart from the declaration it annotates.
#[must_use]
pub fn annotation_on_same_line(root: &SyntaxNode, options: &Options) -> Vec<RuleMatch> {
    placed(root)
        .into_iter()
        .filter(|p| !p.same_line)
        .map(|p| RuleMatch::at(p.annotation.span, options.say("")))
        .collect()
}
