//! Java checks that read the text of an expression, an import or a declaration.
use crate::domain::radix::HEX_RADIX;
use super::jnodes::{annotation_simple_name, annotation_texts, kid, kids};
use super::jsyntax::{annotations_of, class_members, is_test, method_of, name_of};
use crate::domain::checks::tests::junit_serial::superclass;
use super::scope::library_type;
use super::finder_checks::{FindBoxed, Hit, all_descendants};
use std::collections::BTreeSet;
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, text, visits};
use ward_analysis_engine::domain::regex::Builtin;
use ward_analysis_engine::domain::regex::Captures;

/// The groups of the mask pattern: the mask and the value.
const MASK_GROUP: usize = 1;
const VALUE_GROUP: usize = 3;

const EXPRESSION: &str = "expression";

fn pattern(source: &str) -> Builtin {
    Builtin::new(source)
}

fn imported_name(declaration: &SyntaxNode) -> String {
    let written = text(declaration);
    written
        .get("import".len()..written.len().saturating_sub(1))
        .unwrap_or_default()
        .to_owned()
}

fn is_junit4_other(name: &str) -> bool {
    name.starts_with("org.junit.")
        && name != "org.junit.Test"
        && ![
            "org.junit.jupiter.",
            "org.junit.platform.",
            "org.junit.vintage.",
        ]
        .iter()
        .any(|p| name.starts_with(p))
}

/// An import of the JUnit 4 or Jupiter `Test` in a file that uses the other engine.
pub fn wrong_test_annotation() -> FindBoxed {
    Box::new(|root, _| {
        let imports: Vec<(&SyntaxNode, String)> = visits(root, &|k| k == "importDeclaration")
            .into_iter()
            .map(|v| (v.node, imported_name(v.node)))
            .collect();
        let jupiter = imports
            .iter()
            .any(|(_, n)| n.starts_with("org.junit.jupiter."));
        let junit4 = imports.iter().any(|(_, n)| is_junit4_other(n));
        imports
            .iter()
            .filter(|(_, n)| {
                (jupiter && n == "org.junit.Test") || (junit4 && n == "org.junit.jupiter.api.Test")
            })
            .map(|(node, _)| Hit::at(node.span))
            .collect()
    })
}

/// An import of JUnit 4 or JUnit 3.
static JUNIT4_IMPORT: LazyLock<Builtin> =
    LazyLock::new(|| pattern("^import(?:static)?(?:org\\.junit\\.(?!jupiter|platform)|junit\\.framework\\.).*"));

pub(super) fn uses_junit4(root: &SyntaxNode) -> bool {
    let imports: Vec<String> = visits(root, &|k| k == "importDeclaration")
        .into_iter()
        .map(|v| text(v.node))
        .collect();
    imports.iter().all(|t| !t.contains("org.junit.jupiter"))
        && imports.iter().any(|t| JUNIT4_IMPORT.is_whole_match(t))
}

pub(super) fn has_no_parameters(method: &SyntaxNode) -> bool {
    kids(method, "formalParameters")
        .iter()
        .all(|list| list.children.iter().all(|c| c.kind != "formalParameter"))
}

/// A lifecycle method of a test class that lacks the annotation which makes the framework run it.
/// With `junit4_only`, only files of JUnit 3 or 4 are read and a method that something else runs
/// is left out: the tests call it themselves, JUnit 3 finds it by its name, or it overrides a
/// method that JUnit 4 runs.
pub fn unit_test_lifecycle(
    method_name: String,
    annotations: BTreeSet<String>,
    junit4_only: bool,
) -> FindBoxed {
    Box::new(move |root, _| {
        if junit4_only && !uses_junit4(root) {
            return Vec::new();
        }
        lacking(root, &method_name, &annotations)
            .into_iter()
            .filter(|(class, method)| {
                !junit4_only
                    || !(called_by_the_class(class, method) || run_by_parent(root, class, method, &annotations))
            })
            .map(|(_, method)| Hit::with(method.span, name_of(method)))
            .collect()
    })
}

/// The methods named `method_name` without one of the annotations in the bodies that hold a test,
/// each after the class, or the body, that declares it.
fn lacking<'a>(
    root: &'a SyntaxNode,
    method_name: &str,
    annotations: &BTreeSet<String>,
) -> Vec<(&'a SyntaxNode, &'a SyntaxNode)> {
    visits(root, &|k| k == "classBody")
        .into_iter()
        .flat_map(|v| {
            let class = v.parent().unwrap_or(v.node);
            let members = class_members(v.node);
            let tested = members.iter().any(|m| is_test(m));
            members
                .into_iter()
                .filter(move |_| tested)
                .filter(|m| annotations_of(m).is_disjoint(annotations))
                .filter_map(method_of)
                .filter(|m| name_of(m) == method_name && has_no_parameters(m))
                .map(move |m| (class, m))
        })
        .collect()
}

/// Whether a test of the class calls a private method: it is a helper of the tests.
fn called_by_the_class(class: &SyntaxNode, method: &SyntaxNode) -> bool {
    let name = name_of(method);
    let Some(body) = kids(class, "classBody").into_iter().next() else {
        return false;
    };
    let private = body.children.iter().any(|entry| {
        method_of(entry).is_some_and(|m| m.span == method.span)
            && entry.children.iter().any(|c| c.kind == "modifier" && text(c) == "private")
    });
    private
        && class_members(body).into_iter().filter(|member| is_test(member)).any(|member| {
            visits(member, &|k| k == EXPRESSION).iter().any(|v| {
                let called = text(v.node);
                (called == format!("{name}()") || called == format!("this.{name}()"))
                    && v.ancestors.iter().all(|a| a.kind != "classBody")
            })
        })
}

/// Whether JUnit runs the method because of a supertype: the class is a JUnit 3 `TestCase`, or the
/// method overrides one of a class of the file that an annotation makes run. What a superclass
/// outside the file declares is not known, so it excuses nothing.
fn run_by_parent(
    root: &SyntaxNode,
    class: &SyntaxNode,
    method: &SyntaxNode,
    annotations: &BTreeSet<String>,
) -> bool {
    let Some(parent) = superclass(class) else {
        return false;
    };
    if parent == "TestCase" {
        let written = class
            .children
            .windows(2)
            .find(|pair| pair[0].kind == "'extends'")
            .map(|pair| text(&pair[1]));
        return written.as_deref() == Some("junit.framework.TestCase")
            || library_type(root, "TestCase", "junit.framework.TestCase");
    }
    let name = name_of(method);
    visits(root, &|k| k == "classDeclaration")
        .into_iter()
        .filter(|v| name_of(v.node) == parent)
        .flat_map(|v| kids(v.node, "classBody"))
        .flat_map(class_members)
        .filter(|m| method_of(m).is_some_and(|d| name_of(d) == name && has_no_parameters(d)))
        .any(|m| !annotations_of(m).is_disjoint(annotations))
}

/// A retention that ends in `RUNTIME`.
static RUNTIME: LazyLock<Builtin> = LazyLock::new(|| pattern("RUNTIME\\)?$"));

fn is_runtime_retained(annotation_type: &Visit<'_>) -> bool {
    annotation_type
        .ancestors
        .iter()
        .rfind(|a| {
            matches!(
                a.kind.as_str(),
                "typeDeclaration"
                    | "classBodyDeclaration"
                    | "interfaceBodyDeclaration"
                    | "annotationTypeElementDeclaration"
            )
        })
        .is_some_and(|holder| {
            annotation_texts(holder)
                .iter()
                .any(|t| annotation_simple_name(t) == "Retention" && RUNTIME.is_match(t))
        })
}

/// A reflective annotation query for an annotation that is not kept at run time.
pub fn annotation_reflection() -> FindBoxed {
    let query = pattern(
        "^(isAnnotationPresent|getAnnotation|getDeclaredAnnotation|getAnnotationsByType|getDeclaredAnnotationsByType)\\((?:[\\w.]*\\.)?(\\w+)\\.class[,)]",
    );
    Box::new(move |root, _| {
        let mut hidden: BTreeSet<String> = ["Override", "SuppressWarnings"]
            .iter()
            .map(|s| (*s).to_owned())
            .collect();
        for visit in visits(root, &|k| k == "annotationTypeDeclaration") {
            if !is_runtime_retained(&visit) {
                hidden.extend(kid(visit.node, "identifier").map(text));
            }
        }
        visits(root, &|k| k == "methodCall")
            .into_iter()
            .filter(|v| {
                query
                    .captures(&text(v.node))
                    .is_some_and(|found| hidden.contains(found.text(2)))
            })
            .map(|v| Hit::at(v.node.span))
            .collect()
    })
}

fn bound(found: &Captures, group: usize) -> Option<i128> {
    found.text(group).parse().ok()
}

/// A `Math.max(Math.min(...))` clamp whose bounds are in the wrong order.
pub fn constant_clamp() -> FindBoxed {
    let max_of_min = pattern(
        "^Math\\.max\\(\\s*Math\\.min\\(\\s*[^,()]+,\\s*(-?\\d+)\\s*\\)\\s*,\\s*(-?\\d+)\\s*\\)$",
    );
    let min_of_max = pattern(
        "^Math\\.min\\(\\s*Math\\.max\\(\\s*[^,()]+,\\s*(-?\\d+)\\s*\\)\\s*,\\s*(-?\\d+)\\s*\\)$",
    );
    Box::new(move |root, _| {
        visits(root, &|k| k == EXPRESSION)
            .into_iter()
            .filter(|v| {
                let written = text(v.node);
                let written = written.trim();
                if let Some(found) = max_of_min.whole_captures(written) {
                    return bound(&found, 2) > bound(&found, 1);
                }
                min_of_max
                    .whole_captures(written)
                    .is_some_and(|found| bound(&found, 1) > bound(&found, 2))
            })
            .map(|v| Hit::at(v.node.span))
            .collect()
    })
}

fn literal_value(written: &str) -> Option<u128> {
    let digits = written.trim_end_matches(['l', 'L']);
    match digits
        .strip_prefix("0x")
        .or_else(|| digits.strip_prefix("0X"))
    {
        Some(hex) => u128::from_str_radix(hex, HEX_RADIX).ok(),
        None => digits.parse().ok(),
    }
}

/// A `(x & mask) == value` comparison that can never be true because `value` has bits outside the mask.
pub fn bit_mask_comparison() -> FindBoxed {
    let comparison = pattern(
        "^\\(\\s*[^()]*&\\s*(0[xX][0-9a-fA-F]+|\\d+)[lL]?\\s*\\)\\s*(==|!=)\\s*(0[xX][0-9a-fA-F]+|\\d+)[lL]?$",
    );
    Box::new(move |root, _| {
        visits(root, &|k| k == EXPRESSION)
            .into_iter()
            .filter(|v| {
                let written = text(v.node);
                comparison
                    .whole_captures(written.trim())
                    .is_some_and(|found| {
                        let mask = literal_value(found.text(MASK_GROUP));
                        let value = literal_value(found.text(VALUE_GROUP));
                        matches!((mask, value), (Some(mask), Some(value)) if value & !mask != 0)
                    })
            })
            .map(|v| Hit::at(v.node.span))
            .collect()
    })
}

fn uses_of(names: &[&SyntaxNode], name: &str) -> usize {
    names.iter().filter(|n| text(n) == name).count()
}

/// A local that stores a class literal and is never read.
pub fn unused_class_literal() -> FindBoxed {
    let literal = pattern("^(?:[\\w.]+\\.)?\\w+\\.class$");
    Box::new(move |root, _| {
        visits(root, &|k| {
            k == "methodDeclaration" || k == "constructorDeclaration"
        })
        .into_iter()
        .flat_map(|visit| {
            let inside = all_descendants(visit.node);
            let names: Vec<&SyntaxNode> = inside
                .iter()
                .copied()
                .filter(|n| n.kind == "identifier")
                .collect();
            inside
                .iter()
                .copied()
                .filter(|n| n.kind == "variableDeclarator")
                .filter(|d| {
                    kids(d, "variableInitializer")
                        .iter()
                        .any(|i| literal.is_whole_match(&text(i)))
                })
                .filter(|d| {
                    uses_of(
                        &names,
                        &kid(d, "variableDeclaratorId").map(text).unwrap_or_default(),
                    ) == 1
                })
                .map(|d| Hit::at(d.span))
                .collect::<Vec<_>>()
        })
        .collect()
    })
}
