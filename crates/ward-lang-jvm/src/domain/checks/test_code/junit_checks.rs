//! Checks of test classes whose public test methods the framework never runs.
use crate::domain::checks::jnodes::kids;
use crate::domain::checks::jsyntax::{annotations_of, class_members, is_test, method_of, modifier_texts, name_of};
use crate::domain::checks::supertypes::superclass;
use crate::domain::checks::test_code::junit_annotations::{has_no_parameters, uses_junit4};
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, text, visits};
use ward_analysis_engine::domain::regex::JavaRegex;

const TEST_CASE: &str = "TestCase";
/// The annotations of a class that name what runs it.
const RUNNERS: [&str; 2] = ["RunWith", "ExtendWith"];

fn first_leaf(node: &SyntaxNode) -> &SyntaxNode {
    node.children.first().map_or(node, first_leaf)
}

fn is_public(member: &SyntaxNode) -> bool {
    member
        .children
        .iter()
        .any(|child| child.kind == "modifier" && text(child) == "public")
}

/// Whether an inherited JUnit 3 runner may run the methods of the class by their name: it extends
/// `TestCase`, or a class that may do so when none of its own methods has a test annotation. A
/// runner that the class names looks for the annotation.
fn may_run_by_name(visit: &Visit<'_>) -> bool {
    let Some(parent) = superclass(visit.node) else { return false };
    let holders = visit.ancestors.iter().rev().take(2);
    if holders.flat_map(|holder| annotations_of(holder)).any(|name| RUNNERS.contains(&name.as_str())) {
        return false;
    }
    let annotated = || kids(visit.node, "classBody").into_iter().flat_map(class_members).any(is_test);
    parent == TEST_CASE || !annotated()
}

/// Whether the method is a test: it has a test annotation, or it is a `void test...()` method that a
/// JUnit 3 runner may run by its name.
fn runs_as_test(method: &Visit<'_>) -> bool {
    let annotated = method.ancestors.iter().rev().take(2).any(|holder| is_test(holder));
    let class = method.ancestors.iter().rposition(|node| node.kind == "classDeclaration");
    annotated
        || name_of(method.node).starts_with("test")
        && has_no_parameters(method.node)
        && class.is_some_and(|at| {
            may_run_by_name(&Visit { node: method.ancestors[at], ancestors: method.ancestors[..at].to_vec() })
        })
}

/// Whether the method says it overrides another one, which fixes its name.
fn states_override(method: &Visit<'_>) -> bool {
    method.ancestors.iter().rev().take(2).any(|holder| {
        modifier_texts(holder).iter().any(|word| word == "@Override" || word == "@java.lang.Override")
    })
}

/// A method whose name `pattern` does not match as a whole. An `@Override` method has the name its
/// supertype gives it. The name of a test may join several parts with `_`, each of which the
/// pattern must match.
pub fn method_name(pattern: JavaRegex) -> FindBoxed {
    Box::new(move |root, _| {
        visits(root, &|kind| kind == "methodDeclaration")
            .into_iter()
            .filter(|visit| {
                let name = name_of(visit.node);
                !pattern.is_whole_match(&name)
                    && !states_override(visit)
                    && !(name.contains('_') && name.split('_').all(|part| pattern.is_whole_match(part)) && runs_as_test(visit))
            })
            .filter_map(|visit| visit.node.children.iter().find(|child| child.kind == "identifier"))
            .map(|name| Hit::with(name.span, text(name)))
            .collect()
    })
}

/// A public `void test...()` method of a test class that carries no test annotation and that no
/// JUnit 3 runner runs; a test class has a name matching `class_pattern` or extends `TestCase`.
pub fn unit_test_missing_annotation(class_pattern: JavaRegex, junit4_only: bool) -> FindBoxed {
    Box::new(move |root, _| {
        if junit4_only && !uses_junit4(root) {
            return Vec::new();
        }
        visits(root, &|kind| kind == "classDeclaration")
            .into_iter()
            .filter(|visit| !may_run_by_name(visit))
            .map(|visit| visit.node)
            .filter(|class| class_pattern.is_match(&name_of(class)) || superclass(class).as_deref() == Some(TEST_CASE))
            .flat_map(|class| kids(class, "classBody"))
            .flat_map(class_members)
            .filter(|member| is_public(member) && !is_test(member))
            .filter_map(method_of)
            .filter(|method| name_of(method).starts_with("test") && has_no_parameters(method))
            .filter(|method| text(first_leaf(method)) == "void")
            .map(|method| Hit::with(method.span, name_of(method)))
            .collect()
    })
}
