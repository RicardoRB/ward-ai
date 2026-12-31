//! The name of a method that a test framework runs, where underscores are the usual way to write
//! a sentence: the method carries a test attribute of xUnit, NUnit or MSTest, written with its
//! namespace or under an import of it.

use crate::domain::syntax::{attribute_names, child, descendants_of, text};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::UnitTypeFacts;

/// The namespace of each framework and the attributes that make a method a test.
const FRAMEWORKS: [(&str, &[&str]); 3] = [
    ("Xunit", &["Fact", "Theory"]),
    ("NUnit.Framework", &["Test", "TestCase", "TestCaseSource", "Theory"]),
    ("Microsoft.VisualStudio.TestTools.UnitTesting", &["TestMethod", "DataTestMethod"]),
];

/// Whether the match at the end of `path` is in the name of a test method.
pub(super) fn names_one(root: &SyntaxNode, path: &[&SyntaxNode], types: &UnitTypeFacts) -> bool {
    if !path.iter().any(|node| node.kind == "member_name") {
        return false;
    }
    let Some(member) = path.iter().rev().find(|node| node.kind == "member_declaration") else { return false };
    let method = child(member, "member_body").and_then(|body| body.children.first()).is_some_and(|body| body.kind == "method_declaration");
    method && attribute_names(member).iter().any(|written| is_test(written, root, types))
}

fn is_test(written: &str, root: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let written = written.strip_prefix("global::").unwrap_or(written);
    FRAMEWORKS.iter().any(|(namespace, names)| match written.rsplit_once('.') {
        Some((qualifier, name)) => qualifier == *namespace && names.contains(&name),
        None => names.contains(&written) && imports(root, namespace, types),
    })
}

fn imports(root: &SyntaxNode, namespace: &str, types: &UnitTypeFacts) -> bool {
    types.project().is_some_and(|project| project.global_usings.iter().any(|using| using == namespace))
        || descendants_of(root, "using_directive").iter().any(|directive| child(directive, "namespace_or_type_name").is_some_and(|name| text(name) == namespace))
}
