//! Java checks on constructors, loops, catch branches and parameters.
use crate::domain::radix::{HEX_RADIX, OCTAL_RADIX};
use ward_analysis_engine::domain::regex::Builtin;
use super::jnodes::{annotation_simple_name, holder_modifiers, kid, kids, members_of, name};
use super::jsyntax::{annotations_of, assignment_target, is_assignment, type_modifiers, types};
use super::library_names::from_packages;
use super::members;
use super::finder_checks::{FindBoxed, Hit, all_descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{first_descendant, text, visits};

const STATEMENT: &str = "statement";
const ACCESS: [&str; 3] = ["public", "protected", "private"];

fn access(words: &[String]) -> String {
    words
        .iter()
        .find(|w| ACCESS.contains(&w.as_str()))
        .cloned()
        .unwrap_or_default()
}

fn only_constructor(body: &SyntaxNode) -> Option<&SyntaxNode> {
    let mut found = body.children.iter().filter(|member| {
        member.kind == members::MEMBER
            && members::declaration(member).is_some_and(|d| d.kind == members::CONSTRUCTOR)
    });
    let first = found.next()?;
    found.next().is_none().then_some(first)
}

fn is_default(member: &SyntaxNode, type_kind: &str, wrapper: &[String]) -> bool {
    let Some(constructor) = members::declaration(member) else {
        return false;
    };
    let written = text(constructor);
    let Some(open) = written.find('(') else {
        return false;
    };
    let rest = &written[open..];
    let plain = rest
        .strip_prefix("()")
        .is_some_and(|body| body == "{}" || body == "{super();}");
    let own = access(&holder_modifiers(member));
    let matches = if type_kind == "enumDeclaration" {
        own.is_empty() || own == "private"
    } else {
        own == access(wrapper)
    };
    plain && annotations_of(member).is_empty() && matches
}

/// A constructor that does what the compiler's default constructor does.
pub fn unnecessary_constructor() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == "classDeclaration" || k == "enumDeclaration")
            .into_iter()
            .filter_map(|visit| {
                let body = visit
                    .node
                    .children
                    .iter()
                    .find(|c| c.kind == "classBody" || c.kind == "enumBodyDeclarations")?;
                let member = only_constructor(body)?;
                is_default(member, &visit.node.kind, &type_modifiers(&visit))
                    .then(|| Hit::at(member.span))
            })
            .collect()
    })
}

fn unwrapped(declaration: &SyntaxNode) -> &SyntaxNode {
    if declaration.kind.starts_with("generic") {
        declaration.children.last().unwrap_or(declaration)
    } else {
        declaration
    }
}

fn is_utility(type_node: &SyntaxNode) -> bool {
    let all = members_of(type_node);
    let static_member =
        |m: &super::jnodes::Member| holder_modifiers(m.holder).iter().any(|w| w == "static");
    let kind = |m: &super::jnodes::Member| unwrapped(m.node).kind.as_str().to_owned();
    let code: Vec<_> = all
        .iter()
        .filter(|m| matches!(kind(m).as_str(), "methodDeclaration" | "fieldDeclaration"))
        .collect();
    let has_static = code.iter().any(|m| static_member(m));
    let has_instance = code.iter().any(|m| !static_member(m));
    let constructors: Vec<_> = all
        .iter()
        .filter(|m| kind(m) == members::CONSTRUCTOR)
        .collect();
    let inner = all
        .iter()
        .any(|m| kind(m) == "classDeclaration" && !static_member(m));
    has_static
        && !has_instance
        && !inner
        && (constructors.is_empty()
            || constructors
            .iter()
            .any(|c| !holder_modifiers(c.holder).iter().any(|w| w == "private")))
}

/// Whether an ignored annotation of this simple name is the one meant: the default,
/// `SpringBootApplication`, is that of Spring Boot, not a class of the project.
fn names_it(root: &SyntaxNode, written: &str) -> bool {
    annotation_simple_name(written) != "SpringBootApplication"
        || from_packages(root, written, &["org.springframework.boot.autoconfigure"])
}

/// A utility class whose constructor is not hidden.
pub fn hide_utility_class_constructor(ignored: BTreeSet<String>) -> FindBoxed {
    Box::new(move |root, _| {
        types(root)
            .into_iter()
            .filter(|v| v.node.kind == "classDeclaration")
            .filter(|v| {
                let words = type_modifiers(v);
                let annotated = words
                    .iter()
                    .filter(|w| w.starts_with('@'))
                    .any(|w| ignored.contains(annotation_simple_name(w)) && names_it(root, w));
                !annotated
                    && kid(v.node, "'extends'").is_none()
                    && !words.iter().any(|w| w == "private")
                    && is_utility(v.node)
            })
            .map(|v| Hit::with(v.node.span, name(v.node)))
            .collect()
    })
}

fn is_loop(node: &SyntaxNode) -> bool {
    node.kind == STATEMENT
        && node
            .children
            .first()
            .is_some_and(|p| matches!(p.kind.as_str(), "'for'" | "'while'" | "'do'"))
}

/// The name of the `continue` statement `node`, or `Some("")` for a bare one.
fn continue_label(node: &SyntaxNode) -> Option<String> {
    (node.kind == STATEMENT && node.children.first().is_some_and(|c| c.kind == "'continue'"))
        .then(|| node.children.get(1).filter(|c| c.kind == "identifier").map(text))
        .map(Option::unwrap_or_default)
}

/// Whether a `continue` below `node` goes back to the loop labelled `label` (if any): one that
/// names the label, or a bare one that no nested loop catches (`nested` once one is entered).
fn continues_loop(node: &SyntaxNode, label: Option<&str>, nested: bool) -> bool {
    node.children.iter().any(|child| match continue_label(child) {
        Some(name) if name.is_empty() => !nested,
        Some(name) => Some(name.as_str()) == label,
        None => continues_loop(child, label, nested || is_loop(child)),
    })
}

/// A loop whose body ends in `break`, `continue` or `return`.
pub fn loop_ends_with_branch() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == STATEMENT)
            .into_iter()
            .filter(|v| {
                let label = v
                    .parent()
                    .filter(|p| {
                        p.children.len() >= 2 && p.children[0].kind == "identifier"
                    })
                    .map(|p| text(&p.children[0]));
                !continues_loop(v.node, label.as_deref(), false)
            })
            .map(|v| v.node)
            .filter(|node| {
                let parts = &node.children;
                if !parts
                    .first()
                    .is_some_and(|p| matches!(p.kind.as_str(), "'for'" | "'while'" | "'do'"))
                {
                    return false;
                }
                let Some(body) = parts.iter().find(|p| p.kind == STATEMENT) else {
                    return false;
                };
                let Some(block) = body.children.first().filter(|b| b.kind == "block") else {
                    return false;
                };
                kids(block, "blockStatement")
                    .last()
                    .and_then(|last| {
                        last.children
                            .iter()
                            .find(|c| c.kind == STATEMENT && !c.children.is_empty())
                    })
                    .is_some_and(|inner| {
                        matches!(
                            inner.children[0].kind.as_str(),
                            "'break'" | "'continue'" | "'return'"
                        )
                    })
            })
            .map(|node| Hit::at(node.span))
            .collect()
    })
}

fn broad(clause: &SyntaxNode) -> bool {
    const BROAD: [&str; 7] = [
        "Throwable",
        "Exception",
        "RuntimeException",
        "Error",
        "IOException",
        "ReflectiveOperationException",
        "SQLException",
    ];
    kid(clause, "catchType").is_some_and(|ty| {
        kids(ty, "qualifiedName")
            .into_iter()
            .any(|n| BROAD.contains(&text(n).rsplit('.').next().unwrap_or("")))
    })
}

fn catch_body(clause: &SyntaxNode) -> String {
    kid(clause, "block").map(text).unwrap_or_default()
}

/// A `catch` branch with the same body as an earlier branch of the same `try`.
pub fn identical_catch_branches() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == STATEMENT) {
            let clauses = kids(visit.node, "catchClause");
            for (index, clause) in clauses.iter().enumerate().skip(1) {
                if broad(clause) {
                    continue;
                }
                let body = catch_body(clause);
                let earlier = clauses[..index]
                    .iter()
                    .find(|e| !broad(e) && catch_body(e) == body);
                if let Some(earlier) = earlier {
                    hits.push(Hit::with(
                        clause.span,
                        kid(earlier, "catchType").map(text).unwrap_or_default(),
                    ));
                }
            }
        }
        hits
    })
}

fn overwrites_first(body: &str, parameter: &str) -> bool {
    let start = format!("{{{parameter}=");
    if !body.starts_with(&start) || body.starts_with(&format!("{start}=")) {
        return false;
    }
    body.find(';')
        .is_some_and(|end| end > start.len() && !body[start.len()..end].contains(parameter))
}

/// A method that starts by assigning a parameter without reading it.
pub fn overwritten_parameter() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == members::METHOD)
            .into_iter()
            .map(|v| v.node)
            .filter(|method| {
                let body = kid(method, "methodBody").map(text).unwrap_or_default();
                kids(method, "formalParameters")
                    .into_iter()
                    .flat_map(all_descendants)
                    .filter(|n| n.kind == "formalParameter")
                    .any(|parameter| {
                        let last = all_descendants(parameter)
                            .into_iter()
                            .rfind(|n| n.kind == "identifier");
                        last.is_some_and(|id| overwrites_first(&body, &text(id)))
                    })
            })
            .map(|method| Hit::at(method.span))
            .collect()
    })
}

fn nearest_callable<'a>(up: &[&'a SyntaxNode]) -> Option<&'a SyntaxNode> {
    up.iter()
        .rev()
        .find(|a| a.kind == members::METHOD || a.kind == members::CONSTRUCTOR)
        .copied()
}

/// An assignment to a parameter of the method or constructor it is in.
pub fn parameter_assignment() -> FindBoxed {
    let plain = Builtin::new("[A-Za-z_$][\\w$]*");
    Box::new(move |root, _| {
        let mut parameters = Vec::new();
        for list in visits(root, &|k| k == "formalParameters") {
            let Some(callable) = nearest_callable(&list.ancestors) else {
                continue;
            };
            for parameter in all_descendants(list.node)
                .into_iter()
                .filter(|n| n.kind == "formalParameter")
            {
                if let Some(id) =
                    first_descendant(parameter, "variableDeclaratorId", &BTreeSet::new())
                {
                    parameters.push((text(id), callable.span));
                }
            }
        }
        visits(root, &|k| k == "expression")
            .into_iter()
            .filter(|v| is_assignment(v.node))
            .filter_map(|visit| {
                let callable = nearest_callable(&visit.ancestors)?;
                let target = assignment_target(visit.node);
                let known = plain.is_whole_match(&target)
                    && parameters
                        .iter()
                        .any(|(n, s)| *n == target && *s == callable.span);
                known.then(|| Hit::with(visit.node.children[1].span, target))
            })
            .collect()
    })
}

fn is_zero(value: &str) -> bool {
    let cleaned = value.replace('_', "");
    let hex = cleaned.len() > 1 && cleaned[..2].eq_ignore_ascii_case("0x");
    let digits = if hex {
        cleaned.trim_end_matches(['l', 'L'])
    } else {
        cleaned.trim_end_matches(['l', 'L', 'f', 'F', 'd', 'D'])
    };
    let radix = |prefix: &str, base: u32| i64::from_str_radix(&digits[prefix.len()..], base).ok();
    let parsed = if hex {
        radix("0x", HEX_RADIX).map(|n| n as f64)
    } else if digits.len() > 1 && digits[..2].eq_ignore_ascii_case("0b") {
        radix("0b", 2).map(|n| n as f64)
    } else if digits.len() > 1 && digits.starts_with('0') && !digits.contains('.') {
        radix("0", OCTAL_RADIX).map(|n| n as f64)
    } else {
        digits.parse::<f64>().ok()
    };
    parsed == Some(0.0)
}

fn declarators(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    for child in &node.children {
        if child.kind == "variableDeclarator" {
            found.push(child);
        } else if !matches!(child.kind.as_str(), "classBody" | "block") {
            found.extend(declarators(child));
        }
    }
    found
}

fn default_value(declared: &str, value: &str, only_objects: bool) -> bool {
    if value == "null" {
        return true;
    }
    if only_objects {
        return false;
    }
    match declared {
        "boolean" => value == "false",
        "byte" | "short" | "int" | "long" | "float" | "double" => is_zero(value),
        "char" => matches!(value, "'\\0'" | "'\\u0000'"),
        _ => false,
    }
}

/// A non-final field initialized to the default value of its type.
pub fn explicit_initialization(only_objects: bool) -> FindBoxed {
    Box::new(move |root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == "fieldDeclaration") {
            let wrapper = visit
                .ancestors
                .iter()
                .rev()
                .find(|a| a.kind == "typeDeclaration" || a.kind == members::MEMBER);
            if wrapper.is_some_and(|w| w.children.iter().any(|c| text(c) == "final")) {
                continue;
            }
            let declared = first_descendant(visit.node, "typeType", &BTreeSet::new())
                .map(text)
                .unwrap_or_default();
            for declarator in declarators(visit.node) {
                let value = kid(declarator, "variableInitializer").map(text);
                if value.is_some_and(|v| default_value(&declared, &v, only_objects)) {
                    hits.push(Hit::at(declarator.span));
                }
            }
        }
        hits
    })
}
