//! What the body of a test method holds.
use crate::domain::checks::jsyntax::{
    calls_probable_assertion, name_of,
    test_methods,
};
use crate::domain::checks::finder_checks::{Find, FindBoxed, Hit, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::text;

fn called_names(method: &SyntaxNode) -> Vec<String> {
    all_descendants(method)
        .into_iter()
        .filter(|node| node.kind == "methodCall")
        .flat_map(|node| node.children.iter())
        .filter(|c| c.kind == "identifier")
        .map(text)
        .collect()
}

fn calls_any(method: &SyntaxNode, names: &std::collections::BTreeSet<String>) -> bool {
    called_names(method).iter().any(|name| names.contains(name))
}

/// The methods of the file that assert, directly or through another such method of the file.
fn asserting_helpers(root: &SyntaxNode) -> std::collections::BTreeSet<String> {
    let methods: Vec<&SyntaxNode> = all_descendants(root)
        .into_iter()
        .filter(|n| n.kind == "methodDeclaration")
        .collect();
    let mut found = std::collections::BTreeSet::new();
    loop {
        let before = found.len();
        for method in &methods {
            if calls_probable_assertion(method) || calls_any(method, &found) {
                found.insert(name_of(method));
            }
        }
        if found.len() == before {
            return found;
        }
    }
}

/// A test method that calls nothing like an assertion, nor a helper of the file that asserts.
pub const UNIT_TEST_WITHOUT_ASSERT: Find = |root, _| {
    let helpers = asserting_helpers(root);
    test_methods(root)
        .into_iter()
        .filter(|method| !calls_probable_assertion(method) && !calls_any(method, &helpers))
        .map(|method| Hit::with(method.span, name_of(method)))
        .collect()
};

/// The nodes below `node`, without the bodies of the classes declared inside it: their methods are
/// not the test.
fn own_descendants(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    for child in node.children.iter().filter(|c| c.kind != "classBody") {
        found.push(child);
        found.extend(own_descendants(child));
    }
    found
}

/// A branch or loop statement inside a test method.
pub const CONTROL_FLOW_IN_TEST: Find = |root, _| {
    test_methods(root)
        .into_iter()
        .flat_map(own_descendants)
        .filter(|node| {
            node.kind == "statement"
                && node.children.iter().any(|c| {
                    matches!(
                        c.kind.as_str(),
                        "'if'" | "'for'" | "'while'" | "'do'" | "'switch'"
                    )
                })
        })
        .map(|node| Hit::at(node.span))
        .collect()
};

fn assertion_count(method: &SyntaxNode) -> usize {
    all_descendants(method)
        .into_iter()
        .filter(|node| {
            node.kind == "methodCall"
                && node
                    .children
                    .iter()
                    .any(|c| c.kind == "identifier" && text(c).starts_with("assert"))
        })
        .count()
}

/// A test method with more than `max` assertions.
pub fn unit_test_assert_count(max: usize) -> FindBoxed {
    Box::new(move |root, _| {
        test_methods(root)
            .into_iter()
            .filter_map(|method| {
                let count = assertion_count(method);
                (count > max).then(|| Hit::with(method.span, count.to_string()))
            })
            .collect()
    })
}
