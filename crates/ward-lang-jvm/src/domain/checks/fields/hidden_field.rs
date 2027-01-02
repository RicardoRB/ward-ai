//! A local variable or parameter that has the name of a field of an enclosing class.
//!
//! Lambda parameters and catch parameters are not checked.
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{leaves, text, visits};

const CONTAINERS: [&str; 2] = ["classBody", "enumBodyDeclarations"];
const NOT_ENTERED: [&str; 2] = ["classBody", "block"];
const IMPLICITLY_STATIC: [&str; 4] = [
    "interfaceDeclaration",
    "enumDeclaration",
    "recordDeclaration",
    "annotationTypeDeclaration",
];
const OPENERS: [&str; 3] = ["(", "{", "="];
const MEMBER: &str = "classBodyDeclaration";
const PARAMETER: &str = "formalParameter";

struct Field<'a> {
    name: String,
    is_static: bool,
    container: Option<&'a SyntaxNode>,
}

struct Candidate<'a> {
    name: &'a SyntaxNode,
    parameter: bool,
    callable: Option<&'a SyntaxNode>,
    ancestors: Vec<&'a SyntaxNode>,
}

/// The options of the hidden-field check.
#[derive(Debug, Clone, Copy)]
pub struct HiddenOptions {
    /// Whether constructor parameters are not reported.
    pub ignore_constructor_parameter: bool,
    /// Whether the parameter of a setter for its field is not reported.
    pub ignore_setter: bool,
}

fn container<'a>(ancestors: &[&'a SyntaxNode]) -> Option<&'a SyntaxNode> {
    ancestors
        .iter()
        .rev()
        .find(|a| CONTAINERS.contains(&a.kind.as_str()))
        .copied()
}

fn static_before_opener(member: &SyntaxNode) -> bool {
    for leaf in leaves(member) {
        let written = text(leaf);
        if OPENERS.contains(&written.as_str()) {
            return false;
        }
        if written == "static" {
            return true;
        }
    }
    false
}

/// Whether the innermost member around these ancestors is static.
pub fn static_context(ancestors: &[&SyntaxNode]) -> bool {
    ancestors
        .iter()
        .rev()
        .find(|a| a.kind == MEMBER)
        .is_some_and(|m| static_before_opener(m))
}

fn is_same(node: &SyntaxNode, other: &SyntaxNode) -> bool {
    node.span.start_offset() == other.span.start_offset()
        && node.span.end_offset() == other.span.end_offset()
        && node.kind == other.kind
}

/// Whether no instance of `container` is in reach of the code with these ancestors.
fn static_path(ancestors: &[&SyntaxNode], container: &SyntaxNode) -> bool {
    let Some(index) = ancestors.iter().rposition(|a| is_same(a, container)) else {
        return false;
    };
    ancestors[index + 1..].iter().any(|node| {
        IMPLICITLY_STATIC.contains(&node.kind.as_str())
            || (node.kind == MEMBER && static_before_opener(node))
    })
}

fn declarators(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    for child in &node.children {
        if child.kind == "variableDeclarator" {
            found.push(child);
        } else if !NOT_ENTERED.contains(&child.kind.as_str()) {
            found.extend(declarators(child));
        }
    }
    found
}

fn first_leaf(node: &SyntaxNode) -> &SyntaxNode {
    leaves(node).first().copied().unwrap_or(node)
}

fn is_setter_of(method: &SyntaxNode, parameter: &str) -> bool {
    if method.kind != "methodDeclaration" {
        return false;
    }
    let all = leaves(method);
    let Some(open) = all
        .iter()
        .position(|l| text(l) == "(")
        .filter(|&at| at >= 1)
    else {
        return false;
    };
    let returns_void = all[..open - 1].iter().any(|l| text(l) == "void");
    let mut chars = parameter.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    let expected = format!("set{}{}", first.to_uppercase(), chars.as_str());
    returns_void && text(all[open - 1]) == expected
}

fn fields(root: &SyntaxNode) -> Vec<Field<'_>> {
    let mut found = Vec::new();
    for visit in visits(root, &|k| k == "fieldDeclaration") {
        let container = container(&visit.ancestors);
        let is_static = static_context(&visit.ancestors);
        for declarator in declarators(visit.node) {
            found.push(Field {
                name: text(first_leaf(declarator)),
                is_static,
                container,
            });
        }
    }
    found
}

fn candidates(root: &SyntaxNode) -> Vec<Candidate<'_>> {
    let mut found = Vec::new();
    for visit in visits(root, &|k| k == "variableDeclarator" || k == PARAMETER) {
        let parameter = visit.node.kind == PARAMETER;
        if !parameter
            && !visit
                .ancestors
                .iter()
                .any(|a| a.kind == "localVariableDeclaration")
        {
            continue;
        }
        let name = if parameter {
            all_descendants(visit.node)
                .into_iter()
                .find(|n| n.kind == "variableDeclaratorId")
                .map_or(visit.node, first_leaf)
        } else {
            first_leaf(visit.node)
        };
        let callable = visit
            .ancestors
            .iter()
            .rev()
            .find(|a| a.kind == "methodDeclaration" || a.kind == "constructorDeclaration")
            .copied();
        found.push(Candidate {
            name,
            parameter,
            callable,
            ancestors: visit.ancestors,
        });
    }
    found
}

fn exempt(candidate: &Candidate<'_>, name: &str, options: HiddenOptions) -> bool {
    let Some(callable) = candidate.callable.filter(|_| candidate.parameter) else {
        return false;
    };
    (options.ignore_constructor_parameter && callable.kind == "constructorDeclaration")
        || (options.ignore_setter && is_setter_of(callable, name))
}

fn hides_field(candidate: &Candidate<'_>, name: &str, fields: &[Field<'_>]) -> bool {
    fields.iter().filter(|f| f.name == name).any(|field| {
        let Some(container) = field.container else {
            return false;
        };
        (field.is_static || !static_path(&candidate.ancestors, container))
            && candidate
                .ancestors
                .iter()
                .any(|a| std::ptr::eq(*a, container))
    })
}

/// Locals and parameters that hide a field.
pub fn hidden_field(options: HiddenOptions) -> FindBoxed {
    Box::new(move |root, _| {
        let known = fields(root);
        candidates(root)
            .into_iter()
            .filter_map(|candidate| {
                let name = text(candidate.name);
                (!exempt(&candidate, &name, options) && hides_field(&candidate, &name, &known))
                    .then(|| Hit::with(candidate.name.span, name))
            })
            .collect()
    })
}
