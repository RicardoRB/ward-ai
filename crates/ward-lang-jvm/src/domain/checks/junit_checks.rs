//! Checks of test classes whose public test methods the framework never runs.
use super::jnodes::kids;
use super::jsyntax::{class_members, is_test, method_of, name_of};
use super::snippets::{has_no_parameters, uses_junit4};
use super::support::{FindBoxed, Hit, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::regex::JavaRegex;

const TEST_CASE: &str = "TestCase";

fn first_leaf(node: &SyntaxNode) -> &SyntaxNode {
    node.children.first().map_or(node, first_leaf)
}

fn is_public(member: &SyntaxNode) -> bool {
    member
        .children
        .iter()
        .any(|child| child.kind == "modifier" && text(child) == "public")
}

fn extends_test_case(class: &SyntaxNode) -> bool {
    class
        .children
        .iter()
        .filter(|header| header.kind != "classBody")
        .flat_map(all_descendants)
        .any(|node| {
            node.children.is_empty()
                && (text(node) == TEST_CASE || text(node).ends_with(&format!(".{TEST_CASE}")))
        })
}

/// A public `void test...()` method of a test class that carries no test annotation; a test
/// class has a name matching `class_pattern` or extends `TestCase`.
pub fn unit_test_missing_annotation(class_pattern: JavaRegex, junit4_only: bool) -> FindBoxed {
    Box::new(move |root, _| {
        if junit4_only && !uses_junit4(root) {
            return Vec::new();
        }
        visits(root, &|kind| kind == "classDeclaration")
            .into_iter()
            .map(|visit| visit.node)
            .filter(|class| class_pattern.is_match(&name_of(class)) || extends_test_case(class))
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
