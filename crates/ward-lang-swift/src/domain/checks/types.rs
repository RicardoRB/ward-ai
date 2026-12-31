//! Checks of returns, `NSObject` equality and test case classes, and the inheritance names they
//! read.
use super::over_facts::{FactsCheck, Place};
use super::trees::{child, compact, descendants, has_token, leaves, token};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_engine::domain::regex::JavaRegex;
use ward_analysis_engine::domain::rule::ProjectMatch;

/// `swift-implicit-return`: the `return` of a body whose only statement it is.
#[must_use]
pub fn implicit_return(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    sole_returns(root, &mut found);
    found
}

fn sole_returns(node: &SyntaxNode, found: &mut Vec<Span>) {
    let statements = match node.kind.as_str() {
        "closure_expression" => child(node, "statements"),
        // An initializer is left out: it cannot return an expression implicitly, and `return nil` fails it.
        "function_body"
        | "getter_clause"
        | "variable_declaration"
        | "subscript_declaration" => {
            child(node, "code_block").and_then(|block| child(block, "statements"))
        }
        _ => None,
    };
    let keyword = statements
        .and_then(|s| child(s, "statements_impl"))
        .filter(|list| child(list, "statements_impl").is_none())
        .and_then(|list| child(list, "statement"))
        .and_then(|statement| child(statement, "control_transfer_statement"))
        .and_then(|transfer| child(transfer, "return_statement"))
        // A bare `return` has no expression to return implicitly.
        .filter(|statement| child(statement, "expression").is_some())
        .and_then(|statement| leaves(statement).first().copied());
    found.extend(keyword.map(|k| k.span));
    node.children
        .iter()
        .for_each(|child| sole_returns(child, found));
}

static SELF_EQUAL: LazyLock<Option<JavaRegex>> =
    LazyLock::new(|| JavaRegex::new(r"\(lhs:([^,]+),rhs:\1\)->Bool").ok());

/// `swift-nsobject-prefer-isequal`: a `static func ==(lhs: T, rhs: T) -> Bool` in an `@objc` or
/// `NSObject` class.
#[must_use]
pub fn nsobject_prefer_isequal(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    let mut ancestors = Vec::new();
    self_equal(root, &mut ancestors, &mut found);
    found
}

fn self_equal<'a>(
    node: &'a SyntaxNode,
    ancestors: &mut Vec<&'a SyntaxNode>,
    found: &mut Vec<Span>,
) {
    if node.kind == "function_declaration" && is_self_equal(node) && in_objc_class(ancestors) {
        found.push(node.span);
    }
    ancestors.push(node);
    node.children
        .iter()
        .for_each(|child| self_equal(child, ancestors, found));
    ancestors.pop();
}

fn is_self_equal(function: &SyntaxNode) -> bool {
    child(function, "function_head").is_some_and(|head| has_token(head, "static"))
        && child(function, "function_name").is_some_and(|name| compact(name) == "==")
        && child(function, "function_signature").is_some_and(|signature| {
            SELF_EQUAL
                .as_ref()
                .is_some_and(|r| r.is_whole_match(&compact(signature)))
        })
}

fn in_objc_class(ancestors: &[&SyntaxNode]) -> bool {
    for ancestor in ancestors.iter().rev() {
        match ancestor.kind.as_str() {
            "class_declaration" => {
                let marked = ancestor
                    .children
                    .iter()
                    .filter(|c| !c.kind.ends_with("body"))
                    .any(|c| compact(c).contains("@objc"));
                let inherits = child(ancestor, "type_inheritance_clause")
                    .is_some_and(|clause| has_token(clause, "NSObject"));
                return marked || inherits;
            }
            "struct_declaration"
            | "enum_declaration"
            | "protocol_declaration"
            | "actor_declaration"
            | "extension_declaration" => return false,
            _ => {}
        }
    }
    false
}

/// The simple name a type declaration declares (`SwiftInheritance.nameOf`).
#[must_use]
pub fn declared_name(declaration: &SyntaxNode) -> Option<String> {
    let name = if declaration.kind == "extension_declaration" {
        child(declaration, "type_identifier")
    } else {
        declaration
            .children
            .iter()
            .find(|c| c.kind.ends_with("_name"))
    };
    name.map(simple)
}

/// The simple names of the types a declaration inherits (`SwiftInheritance.inherited`).
#[must_use]
pub fn inherited(declaration: &SyntaxNode) -> Vec<String> {
    child(declaration, "type_inheritance_clause")
        .map(|clause| {
            descendants(clause, "type_inheritance_item")
                .into_iter()
                .map(simple)
                .collect()
        })
        .unwrap_or_default()
}

fn simple(node: &SyntaxNode) -> String {
    let mut text = compact(node);
    loop {
        let next = without_generic_group(&text);
        if next == text {
            break;
        }
        text = next;
    }
    text.rsplit('.').next().unwrap_or_default().to_owned()
}

/// Removes every innermost `<...>` group, as `replaceAll("<[^<>]*>", "")` does.
fn without_generic_group(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(open) = rest.find('<') {
        let after = &rest[open + 1..];
        match after.find(['<', '>']) {
            Some(at) if after.as_bytes()[at] == b'>' => {
                out.push_str(&rest[..open]);
                rest = &after[at + 1..];
            }
            Some(at) => {
                out.push_str(&rest[..=open + at]);
                rest = &after[at..];
            }
            None => break,
        }
    }
    out.push_str(rest);
    out
}

/// `swift-final-test-case`: a non-final `XCTestCase` subclass that no class of the project
/// inherits.
pub struct FinalTestCase {
    /// The message of the rule.
    pub message: String,
}

/// What one file says about its test case classes.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TestCaseFacts {
    /// The names that the classes of the file inherit.
    inherited: BTreeSet<String>,
    /// The non-final `XCTestCase` subclasses of the file, in document order.
    subclasses: Vec<(String, Place)>,
}

impl FactsCheck for FinalTestCase {
    type Facts = TestCaseFacts;

    fn read(&self, root: &SyntaxNode) -> TestCaseFacts {
        let classes = descendants(root, "class_declaration");
        let inherited_names = classes.iter().flat_map(|class| inherited(class)).collect();
        let subclasses = classes
            .iter()
            .filter(|class| !class.children.iter().any(|c| token(c) == Some("final")) && inherited(class).iter().any(|name| name == "XCTestCase"))
            .filter_map(|class| Some((declared_name(class)?, Place(class.span))))
            .collect();
        TestCaseFacts { inherited: inherited_names, subclasses }
    }

    fn report(&self, files: BTreeMap<&str, TestCaseFacts>) -> Vec<ProjectMatch> {
        let inherited_anywhere: BTreeSet<&String> = files.values().flat_map(|file| &file.inherited).collect();
        files
            .iter()
            .flat_map(|(path, file)| file.subclasses.iter().map(move |subclass| (path, subclass)))
            .filter(|(_, (name, _))| !inherited_anywhere.contains(name))
            .map(|(path, (_, place))| ProjectMatch { path: (*path).to_owned(), span: Some(place.0), message: self.message.clone() })
            .collect()
    }
}
