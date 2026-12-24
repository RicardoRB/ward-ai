//! Checks of test classes whose public test methods the framework never runs.
use super::jnodes::kids;
use super::jsyntax::{annotations_of, class_members, is_test, method_of, name_of};
use super::junit_serial::superclass;
use super::snippets::{has_no_parameters, uses_junit4};
use super::support::{FindBoxed, Hit};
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
